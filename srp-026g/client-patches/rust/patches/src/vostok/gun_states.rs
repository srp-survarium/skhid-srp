//! What a gun does in the game's memory, for patch 485 (gun_states): each thing it can do is an object of the game's, made by
//! its cook, which has its clips and its sounds and is drawn by them; what goes on in it is here, on the match's own thread.
//! It hears from its user's clips when to shoot and when it is over. The rule is game-core's.

use core::ffi::CStr;
use core::iter::successors;

use engine_math::GameTime;
use game_core::action::{Burst, Hurry, Loading, ShotClips, Throwing, Trigger};

use super::artefact_hunt::RuleReader;
use super::ActionMask;
use super::deserialize::throwable;
use super::gun::{InHand, load as load_gun, make, rounds, set_rounds, stack};
use super::gun_life::Hearer;
use super::hook::Thread;
use super::reload::{self, AnimationEvent};
use super::saving::Saving;
use super::sponge::{Held, held};
use super::world::{floats, read};
use super::{duplet, mechanism, recoil};
use crate::raw::{self, image};

/// A clip is over,
const CLIP_OVER: &CStr = c"\x01";
/// and the second one of a strike.
const STRIKE_OVER: &CStr = c"\x03";
const SHOOT: &CStr = c"shoot";
const SOUNDS: &CStr = c"sound_events";
/// Patch 205's own: a magazine sits in the gun, a while before its clip is over.
const SEATED: &CStr = c"reload_commit";

/// It waits for no clip, and makes no sound yet.
const NONE: u8 = 0xFF;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Does {
    Show,
    Hide,
    Idle,
    /// It is loaded with a magazine,
    Reload,
    /// or round by round: with parts of its own.
    LoadByRounds,
    Load(Loading),
    Chamber,
    Shoot(ShotClips),
    /// A throw has parts too.
    Throw,
    Thrown(Throwing),
    Strike,
}

/// What a state is: what it does, the sounds it makes, and how many clips it has to wait for.
#[derive(Clone, Copy)]
struct Class {
    does: Does,
    sounds: Option<unsafe fn(raw::WeaponState) -> raw::WeaponSoundEffect>,
    clips: u8,
}

impl Class {
    fn of(methods: u32) -> Class {
        type At = raw::WeaponState;
        let (does, sounds, clips): (_, Option<unsafe fn(At) -> _>, _) = match methods {
            image::STATE_SHOW => (Does::Show, Some(At::sounds_158), 5),
            image::STATE_HIDE => (Does::Hide, Some(At::sounds_158), 5),
            image::STATE_IDLE | image::STATE_DOUBLE_IDLE | image::STATE_PISTOL_IDLE | image::STATE_PREVIEW => (Does::Idle, None, 0),
            image::STATE_RELOAD => (Does::Reload, Some(At::sounds_158), 5),
            image::STATE_DOUBLE_RELOAD | image::STATE_PISTOL_RELOAD => (Does::Reload, Some(At::sounds_170), 10),
            image::SHOTGUN_RELOAD_STATE_VTABLE => (Does::LoadByRounds, None, 0),
            image::STATE_LOADING_OPEN => (Does::Load(Loading::Open), Some(At::sounds_168), 5),
            image::STATE_LOADING_PUSH => (Does::Load(Loading::Push), Some(At::sounds_168), 5),
            image::STATE_LOADING_CLOSE => (Does::Load(Loading::Close), Some(At::sounds_170), 5),
            image::STATE_CHAMBER => (Does::Chamber, Some(At::sounds_168), 9),
            image::STATE_FIRE => (Does::Shoot(ShotClips::Alike), Some(At::sounds_168), 9),
            image::STATE_DOUBLE_FIRE => (Does::Shoot(ShotClips::SecondBarrel), Some(At::sounds_170), 10),
            image::STATE_PISTOL_FIRE => (Does::Shoot(ShotClips::LastRound), Some(At::sounds_170), 10),
            image::THROW_GRENADE_STATE_VTABLE => (Does::Throw, None, 0),
            image::STATE_GRENADE_PULL => (Does::Thrown(Throwing::Pull), Some(At::sounds_160), 4),
            image::STATE_GRENADE_HOLD => (Does::Thrown(Throwing::Hold), Some(At::sounds_160), 4),
            image::STATE_GRENADE_RELEASE => (Does::Thrown(Throwing::Release), Some(At::sounds_160), 4),
            image::STATE_STRIKE => (Does::Strike, Some(At::sounds_160), 4),
            _ => panic!("gun: a state of no kind"),
        };
        Class { does, sounds, clips }
    }
}

/// One of the things a gun does, or a part of one.
pub(super) struct State<'t> {
    at: raw::WeaponState,
    class: Class,
    hands: InHand<'t>,
}

impl<'t> InHand<'t> {
    /// What it does now.
    pub(super) fn action(&self) -> State<'t> {
        State::of(self.state(), *self)
    }
}

impl<'t> State<'t> {
    fn of(at: raw::WeaponState, hands: InHand<'t>) -> Self {
        // SAFETY: `InHand::of`'s contract: a gun's states, and their parts, live as long as it.
        State { at, class: Class::of(unsafe { read(at.vtable()) }), hands }
    }

    pub(super) fn begin(&self) {
        self.set_done(false);
        match self.class.does {
            Does::Idle => return,
            Does::LoadByRounds => return self.turn_to(Does::Load(Loading::Open)),
            Does::Throw => {
                self.grenade().take_up(self.hands);
                return self.turn_to(Does::Thrown(Throwing::Pull));
            }
            _ => {}
        }
        let weapon = self.hands.weapon;
        self.hear_the_end();
        // SAFETY: `InHand::of`'s contract; a state has what its class says.
        unsafe {
            self.at.awaited().write(NONE);
            match self.class.does {
                Does::Hide => self.at.is_away().write(0),
                Does::Reload => {
                    self.hear_the_seat();
                    self.unchamber();
                }
                Does::Load(Loading::Open) => self.unchamber(),
                Does::Shoot(clips) => {
                    self.set_burst(Burst::of(&self.trigger()));
                    self.hear_shots();
                    if clips != ShotClips::Alike {
                        self.at.firing().last_clips().write(clips.begins_last(read(weapon.loaded())).into());
                    }
                }
                Does::Thrown(Throwing::Pull) => self.thrown_of().pull(self.hands),
                Does::Thrown(Throwing::Release) => self.hear_shots(),
                Does::Strike => {
                    self.hear_shots();
                    self.at.struck().write(0);
                }
                _ => {}
            }
        }
        self.make_sounds(NONE);
    }

    /// A tick of it.
    pub(super) fn go_on(&self) {
        match self.class.does {
            Does::Shoot(_) => {
                let mut burst = self.burst();
                burst.tick(&self.trigger());
                self.set_burst(burst);
            }
            Does::LoadByRounds => {
                let part = self.part();
                let Does::Load(now) = part.class.does else { panic!("gun: a part of loading") };
                let weapon = self.hands.weapon;
                // SAFETY: `InHand::of`'s contract.
                let next = unsafe {
                    let from = weapon.retained_ammo().map(|item| stack(item));
                    let hurry = Hurry { fires: self.holds(ActionMask::FIRE), aims: self.holds(ActionMask::AIM) };
                    part.done().then(|| now.next(&make(weapon), rounds(weapon), from, hurry))
                };
                if let Some(next) = next.flatten() {
                    self.go_on_to(part, Does::Load(next));
                }
            }
            Does::Throw => {
                let part = self.part();
                let held = self.grenade().is_held(self.hands);
                if part.thrown().is_ready(part.done(), held)
                    && let Some(next) = part.thrown().next(held)
                {
                    self.go_on_to(part, Does::Thrown(next));
                }
            }
            _ => {}
        }
    }

    pub(super) fn end(&self) {
        // SAFETY: `InHand::of`'s contract.
        unsafe {
            match self.class.does {
                Does::Idle => return,
                Does::LoadByRounds | Does::Throw => {
                    self.part().end();
                    self.at.set_part(None);
                    if self.class.does == Does::Throw {
                        self.grenade().put_back();
                    }
                    return;
                }
                Does::Thrown(Throwing::Release) => self.hears_no_more(SHOOT),
                Does::Strike if read(self.at.struck()) != 0 && !self.done() => self.hears_no_more(STRIKE_OVER),
                _ => {}
            }
            let sounds = self.sounds();
            self.hands.stop_listening(SOUNDS, sounds.address());
            raw::engine_stop_sounds(Some(sounds));
            self.hears_no_more(CLIP_OVER);
            self.at.awaited().write(NONE);
        }
        match self.class.does {
            Does::Shoot(_) | Does::Strike => self.hears_no_more(SHOOT),
            Does::Reload => self.hears_no_more(SEATED),
            _ => {}
        }
    }

    /// Whether its gun may do something else: a grenade in the hand is not put back.
    pub(super) fn lets_go(&self) -> bool {
        if self.class.does != Does::Throw {
            return true;
        }
        let part = self.part();
        // SAFETY: `InHand::of`'s contract: a part of a throw.
        let frees = unsafe { read(part.at.frees()) } != 0;
        let grenade = self.grenade();
        frees && part.thrown().is_ready(part.done(), grenade.is_held(self.hands)) || grenade.is_spent(self.hands.thread)
    }

    /// One of its clips is over.
    fn is_over(&self, event: raw::AnimationCallbackParams) {
        self.set_done(true);
        let weapon = self.hands.weapon;
        // SAFETY: `InHand::of`'s contract; an event lives while it is heard.
        unsafe {
            let mut last = true;
            match self.class.does {
                Does::Idle | Does::LoadByRounds | Does::Throw => panic!("gun: a clip of what has none"),
                Does::Show | Does::Thrown(Throwing::Pull | Throwing::Release) | Does::Load(Loading::Open) => {}
                Does::Hide => self.at.is_away().write(1),
                Does::Reload => self.fill(),
                Does::Load(Loading::Push) => {
                    load_gun(weapon, |rounds, make, from| rounds.push(make, from));
                    self.is_loaded();
                }
                Does::Load(Loading::Close) => {
                    self.at.loaded().write(1);
                    if read(weapon.chamber_on_reload()) != 0 && read(weapon.loaded()) != 0 {
                        self.chamber();
                    }
                }
                Does::Chamber => self.chamber(),
                Does::Thrown(Throwing::Hold) => last = false,
                Does::Shoot(clips) => {
                    let over = self.burst().is_over(&self.trigger()) || mechanism::is_run_down(self.hands.thread, weapon);
                    self.set_done(over);
                    last = over;
                    if clips != ShotClips::Alike {
                        let is_last = clips.goes_on_last(read(weapon.loaded()));
                        self.at.firing().last_clips().write(is_last.into());
                        last |= is_last;
                    }
                    event.again().write((!last).into());
                }
                Does::Strike => {
                    if read(self.at.struck()) == 0 {
                        self.at.struck().write(1);
                        self.set_done(false);
                        self.hear_the_strike();
                    }
                }
            }
            event.stop().write(last.into());
        }
    }

    /// Its clip shoots.
    fn shoots(&self, event: raw::AnimationCallbackParams) {
        // SAFETY: `InHand::of`'s contract; an event lives while it is heard.
        unsafe {
            match self.class.does {
                Does::Shoot(_) => {
                    let mut burst = self.burst();
                    // it does not wait for a round it does not have
                    if burst.left == 0 {
                        return;
                    }
                    self.hands.shoot(event);
                    if burst.left == 2 && duplet::shoots_both(self.hands.thread, self.hands.weapon) {
                        burst.left = 1;
                        self.set_burst(burst);
                        self.hands.shoot(event);
                    }
                    burst.shot(&self.trigger());
                    self.set_burst(burst);
                }
                Does::Strike => self.strike(GameTime(read(event.time()))),
                Does::Thrown(Throwing::Release) => {
                    if read(event.object()) == self.hands.user.address() && self.awaits(event) {
                        self.thrown_of().launch(self.hands);
                    }
                }
                _ => panic!("gun: a shot of what does not shoot"),
            }
        }
    }

    /// The stock hits what is before its user's eyes: a bullet that flies no farther.
    fn strike(&self, now: GameTime) {
        let InHand { weapon, user, .. } = self.hands;
        // SAFETY: `InHand::of`'s contract.
        unsafe {
            let eye: [f32; 16] = floats(user.eye());
            let reach = read(weapon.melee_distance());
            let velocity = [eye[8] * reach, eye[9] * reach, eye[10] * reach];
            raw::engine_emit_bullet(
                Some(weapon),
                weapon.bullet_manager(),
                eye[12..].as_ptr(),
                velocity.as_ptr(),
                weapon.melee_data().cast_const().cast(),
                now.0,
                weapon.initiator(),
                weapon.receiver().map_or(0, |receiver| receiver.address()) as usize as *mut _,
                0,
            );
        }
    }

    /// The new ammunition is in the gun. That comes to the same twice as once: a reload that is left after it is seated has
    /// done it, and one that goes on does it again at its end.
    fn fill(&self) {
        let weapon = self.hands.weapon;
        // SAFETY: `InHand::of`'s contract.
        unsafe {
            self.unchamber();
            if !reload::keeps_counts(self.hands, self.at) {
                load_gun(weapon, |rounds, make, from| rounds.fill(make, from));
            }
        }
        self.is_loaded();
    }

    fn is_loaded(&self) {
        // SAFETY: `InHand::of`'s contract.
        unsafe {
            recoil::forget(self.hands.weapon);
            self.hands.weapon.auto_reload().write(0);
        }
    }

    fn unchamber(&self) {
        // SAFETY: `InHand::of`'s contract.
        unsafe {
            let mut inside = rounds(self.hands.weapon);
            inside.unchamber(&make(self.hands.weapon));
            set_rounds(self.hands.weapon, inside);
        }
    }

    fn chamber(&self) {
        // SAFETY: `InHand::of`'s contract.
        unsafe {
            let mut inside = rounds(self.hands.weapon);
            inside.chamber();
            set_rounds(self.hands.weapon, inside);
        }
    }

    /// A world is written: `to` it, and its sounds to what goes with it.
    pub(super) fn save(&self, writer: Option<raw::BufferWriter>, effects: Option<raw::BufferWriter>) {
        let thread = self.hands.thread;
        // SAFETY: `InHand::of`'s contract, and `writer` and `effects` are the live ones of the world the thread saves.
        unsafe {
            let to = |of| Saving::of(writer, of, thread);
            to(c"survarium::weapon_core_base_state").bool(c"m_animation_has_been_ended", self.done());
            match self.class.does {
                Does::Idle => return,
                Does::LoadByRounds | Does::Throw => {
                    let part = self.part();
                    let index = self.parts().position(|one| one == part.at).expect("gun: one of its parts");
                    to(c"vostok::ai::fsm").u8(c"state_id", index as u8);
                    part.save(writer, effects);
                    if self.class.does == Does::Throw {
                        self.grenade().save(&to(c"survarium::weapon_core_throw_grenade_state"));
                    }
                    return;
                }
                _ => {}
            }
            to(c"survarium::weapon_core_animation_end_aware_state").u8(c"m_index_of_animation_to_wait", read(self.at.awaited()));
            match self.class.does {
                Does::Shoot(clips) => {
                    let (burst, to) = (self.burst(), to(c"survarium::weapon_core_fire_state_base"));
                    to.u8(c"m_bullets_in_queue", burst.left);
                    to.bool(c"m_can_reset_fire_queue", burst.let_go);
                    if clips != ShotClips::Alike {
                        to.u8(c"m_weapon_animation_index", read(self.at.firing().last_clips()));
                    }
                }
                Does::Strike => {
                    to(c"survarium::weapon_core_melee_state").bool(c"m_melee_animation_ended", read(self.at.struck()) != 0);
                }
                _ => {}
            }
            let sound = self.sounds().index().cast_const();
            raw::engine_append_packet_bytes(effects, sound, 1);
        }
    }

    /// It is as a world has it, which begins it: it hears what it did there.
    pub(super) fn load_from(&self, from: &RuleReader<'_>, effects: Option<raw::BufferReader>) {
        const ENDS: &str = "gun: a world that ends in what it does";
        let byte = || from.parse(|from| from.u8()).expect(ENDS);
        self.set_done(byte() != 0);
        // SAFETY: `InHand::of`'s contract; a state has what its class says.
        unsafe {
            match self.class.does {
                Does::Idle => return,
                Does::LoadByRounds | Does::Throw => {
                    let part = self.parts().nth(byte().into()).expect("gun: one of its parts");
                    self.at.set_part(Some(part));
                    State::of(part, self.hands).load_from(from, effects);
                    if self.class.does == Does::Throw {
                        let (slot, index) = (byte(), byte());
                        self.grenade().load(self.hands, slot, index);
                    }
                    return;
                }
                _ => {}
            }
            self.hear_the_end();
            self.at.awaited().write(byte());
            match self.class.does {
                Does::Hide => self.at.is_away().write(self.done().into()),
                Does::Reload => self.hear_the_seat(),
                Does::Shoot(clips) => {
                    self.set_burst(Burst { left: byte(), let_go: byte() != 0 });
                    self.hear_shots();
                    if clips != ShotClips::Alike {
                        self.at.firing().last_clips().write((byte() == 1).into());
                    }
                }
                Does::Thrown(Throwing::Release) => self.hear_shots(),
                Does::Strike => {
                    self.hear_shots();
                    let struck = byte() != 0;
                    self.at.struck().write(struck.into());
                    if struck {
                        self.hear_the_strike();
                    }
                }
                _ => {}
            }
            // a world may come without what goes with it
            let effects = RuleReader::from_raw(self.hands.thread, effects);
            self.make_sounds(effects.parse(|from| from.u8()).unwrap_or(NONE));
        }
    }

    fn hear_the_end(&self) {
        self.hears(CLIP_OVER, super::gun_states_on_clip_over_entry());
    }

    fn hear_shots(&self) {
        self.hears(SHOOT, super::gun_states_on_shot_entry());
    }

    fn hear_the_strike(&self) {
        self.hears(STRIKE_OVER, super::gun_states_on_struck_entry());
    }

    fn hear_the_seat(&self) {
        self.hears(SEATED, super::gun_states_on_seated_entry());
    }

    fn hears(&self, channel: &'static CStr, entry: super::hook::CallbackEntry<super::OrigStateHears>) {
        let of = self.at.address();
        let method = [entry.entry() as usize as u32, 0, of];
        self.hands.listen(channel, &Hearer { manager: image::EVENT_MEMBER_FUNCTOR, method, key: of }, 0);
    }

    fn hears_no_more(&self, channel: &'static CStr) {
        self.hands.stop_listening(channel, self.at.address());
    }

    /// Its clips tell of its sounds from now on, the last of which was this.
    fn make_sounds(&self, last: u8) {
        let sounds = self.sounds();
        // SAFETY: `InHand::of`'s contract.
        unsafe { sounds.index().write(last) };
        let method = [image::ON_SOUND_EVENT, sounds.address(), 0];
        self.hands.listen(SOUNDS, &Hearer { manager: image::SOUND_FUNCTOR, method, key: sounds.address() }, 0);
    }

    fn sounds(&self) -> raw::WeaponSoundEffect {
        // SAFETY: a state of its class has its sounds there.
        unsafe { self.class.sounds.expect("gun: what makes sounds")(self.at) }
    }

    /// Whether it is this clip that it waits for.
    fn awaits(&self, event: raw::AnimationCallbackParams) -> bool {
        // SAFETY: `InHand::of`'s contract; the clip it waits for is looked for among its own.
        unsafe {
            let awaited = read(self.at.awaited());
            awaited < self.class.clips && read(self.at.clips().add(awaited.into())) == read(event.clip())
        }
    }

    pub(super) fn done(&self) -> bool {
        // SAFETY: `InHand::of`'s contract.
        unsafe { read(self.at.done()) != 0 }
    }

    fn set_done(&self, done: bool) {
        // SAFETY: `InHand::of`'s contract.
        unsafe { self.at.done().write(done.into()) };
    }

    fn holds(&self, key: ActionMask) -> bool {
        self.hands.actions().intersection(key) != ActionMask::NONE
    }

    fn trigger(&self) -> Trigger {
        let weapon = self.hands.weapon;
        // SAFETY: `InHand::of`'s contract: a gun fires in one of its ways.
        unsafe {
            Trigger {
                held: self.holds(ActionMask::FIRE),
                most: read(weapon.fire_queue_types().add(read(weapon.fire_queue()).into())),
                rounds: rounds(weapon),
                has_chamber: read(weapon.has_chamber()) != 0,
            }
        }
    }

    fn burst(&self) -> Burst {
        // SAFETY: `InHand::of`'s contract, of one that shoots.
        unsafe { Burst { left: read(self.at.firing().queued()), let_go: read(self.at.firing().let_go()) != 0 } }
    }

    fn set_burst(&self, burst: Burst) {
        // SAFETY: as above.
        unsafe {
            self.at.firing().queued().write(burst.left);
            self.at.firing().let_go().write(burst.let_go.into());
        }
    }

    fn parts(&self) -> impl Iterator<Item = raw::WeaponState> {
        // SAFETY: `InHand::of`'s contract, of one that has parts.
        unsafe { successors(self.at.first_part(), |part| part.next()) }
    }

    fn part(&self) -> State<'t> {
        // SAFETY: as above: while it goes on, one of them does.
        State::of(unsafe { self.at.part() }.expect("gun: a part of what it does"), self.hands)
    }

    fn turn_to(&self, does: Does) {
        let next = self.parts().map(|part| State::of(part, self.hands)).find(|part| part.class.does == does);
        let next = next.expect("gun: a part of what it does");
        // SAFETY: as above.
        unsafe { self.at.set_part(Some(next.at)) };
        next.begin();
    }

    fn go_on_to(&self, part: State<'_>, does: Does) {
        part.end();
        // SAFETY: `InHand::of`'s contract.
        unsafe { self.hands.weapon.state_changed().write(1) };
        self.turn_to(does);
    }

    fn thrown(&self) -> Throwing {
        let Does::Thrown(part) = self.class.does else { panic!("gun: a part of a throw") };
        part
    }

    /// The throw it is, and the one it is a part of.
    fn grenade(&self) -> Grenade {
        // SAFETY: `InHand::of`'s contract: it is a throw.
        Grenade(unsafe { self.at.throw_grenade() })
    }

    fn thrown_of(&self) -> Grenade {
        // SAFETY: as above: it is a part of a throw.
        Grenade(unsafe { self.at.throw_of() }.expect("gun: a throw"))
    }
}

/// What a throw has in the hand.
#[derive(Clone, Copy)]
struct Grenade(raw::ThrowGrenadeState);

impl Grenade {
    /// The one its user chose.
    fn take_up(self, hands: InHand<'_>) {
        // SAFETY: `InHand::of`'s contract, of a throw.
        unsafe {
            self.0.grenade_index().write(NONE);
            self.take(hands, read(hands.inventory().grenade_slot()));
        }
    }

    /// # Safety
    /// `InHand::of`'s contract, of a throw.
    unsafe fn take(self, hands: InHand<'_>, slot: u32) {
        let mut none = raw::InventorySlotStorage::zeroed();
        // SAFETY: the caller's; a slot without an item is only read.
        unsafe {
            let from = throwable(hands.inventory(), slot).unwrap_or(none.handle());
            raw::engine_item_assign(Some(self.0.held()), Some(from));
        }
    }

    fn put_back(self) {
        let mut none = raw::InventorySlotStorage::zeroed();
        // SAFETY: a throw keeps what it holds; a slot without an item is only read.
        unsafe { raw::engine_item_assign(Some(self.0.held()), Some(none.handle())) };
    }

    /// The slot it is of, 23 for nothing.
    fn slot(self) -> u32 {
        // SAFETY: a throw keeps what it holds.
        unsafe { self.0.grenade().map_or(super::gun::NO_SLOT, |item| read(item.inventory_slot())) }
    }

    /// Whether its user still holds the key that chose it.
    fn is_held(self, hands: InHand<'_>) -> bool {
        // SAFETY: `InHand::of`'s contract.
        unsafe { read(hands.inventory().grenade_slot()) == self.slot() }
    }

    /// The pin goes out of the next of them.
    fn pull(self, hands: InHand<'_>) {
        // SAFETY: `InHand::of`'s contract, of a throw.
        unsafe {
            let index = match held(hands.thread, self.0) {
                Held::Nothing => NONE,
                Held::Sponge(sponge) => {
                    sponge.pull();
                    0
                }
                Held::Grenades(set) => {
                    let of = stack(set.item());
                    // the game takes the last of a stack, and the second of what does not stack
                    let next = if of.stacks { of.count.wrapping_sub(1) as u8 } else { 1 };
                    grenade(set, next).map_or(NONE, |_| raw::engine_pull_pin(Some(set), read(hands.user.time())))
                }
            };
            self.0.grenade_index().write(index);
        }
    }

    /// It flies.
    fn launch(self, hands: InHand<'_>) {
        // SAFETY: `InHand::of`'s contract, of a throw: what it holds is in its user's inventory.
        unsafe {
            let Some(item) = self.0.grenade() else { return };
            let index = read(self.0.grenade_index());
            let mut hand = [0.0f32; 16];
            raw::engine_hand_transform(item.address() as usize as *mut _, hand.as_mut_ptr().cast());
            raw::engine_set_scale(hand.as_mut_ptr(), [1.0; 3].as_ptr());
            match held(hands.thread, self.0) {
                Held::Nothing => {}
                Held::Sponge(sponge) if index == 0 => sponge.throw(&hand, &floats(hands.user.eye())),
                Held::Sponge(_) => {}
                Held::Grenades(set) => {
                    if grenade(set, index).is_some() {
                        raw::engine_launch_grenade(index.into(), Some(set), hand.as_ptr(), hands.user.eye());
                    }
                }
            }
        }
    }

    /// Whether what flew is no more.
    fn is_spent(self, thread: &Thread) -> bool {
        // SAFETY: a throw keeps what it holds, and a set its grenades.
        unsafe {
            let index = read(self.0.grenade_index());
            match held(thread, self.0) {
                Held::Nothing => false,
                Held::Sponge(sponge) => index == 0 && sponge.zone_active(),
                Held::Grenades(set) => grenade(set, index).is_some_and(|grenade| read(grenade.spent()) != 0),
            }
        }
    }

    fn save(self, to: &Saving<'_>) {
        to.u8(c"static_cast< u8 >( m_grenade_set->profile_slot_id() )", self.slot() as u8);
        // SAFETY: a throw lives as long as its gun.
        to.u8(c"m_grenade_index", unsafe { read(self.0.grenade_index()) });
    }

    /// # Safety
    /// `InHand::of`'s contract, of a throw.
    unsafe fn load(self, hands: InHand<'_>, slot: u8, index: u8) {
        // SAFETY: the caller's.
        unsafe {
            self.take(hands, slot.into());
            self.0.grenade_index().write(index);
        }
    }
}

/// One of a set's grenades, if it has it.
///
/// # Safety
/// `set` is live.
pub(super) unsafe fn grenade(set: raw::GrenadeSet, index: u8) -> Option<raw::GrenadeCore> {
    // SAFETY: the caller's: a set's grenades are made with it.
    unsafe {
        let (first, index) = (set.grenades()?, usize::from(index));
        let count = set.grenades_end()?.index_from(first)?;
        (index < count).then(|| first.at(index).grenade()).flatten()
    }
}

/// A state of a gun which its user's clips tell something.
pub struct HearingState<'t> {
    state: raw::WeaponState,
    thread: &'t Thread,
}

impl<'t> HearingState<'t> {
    /// # Safety
    /// One of the states here, of a gun in the hands of a player: it stops listening before it leaves them.
    pub(in crate::vostok) unsafe fn from_raw(thread: &'t Thread, state: Option<raw::WeaponState>) -> Self {
        HearingState { state: state.expect("gun: who hears"), thread }
    }

    fn state(&self) -> State<'t> {
        // SAFETY: `from_raw`'s contract.
        State::of(self.state, unsafe { InHand::of(self.state.gun(), self.thread) })
    }

    /// A clip is over: one of its gun's or its user's.
    pub fn clip_is_over(&self, event: &AnimationEvent<'_>) {
        let (state, event) = (self.state(), event.raw());
        // SAFETY: an event lives while it is heard.
        unsafe {
            event.stop().write(0);
            if state.hands.is_of(read(event.object())) && state.awaits(event) {
                state.is_over(event);
            }
        }
    }

    pub fn shoots(&self, event: &AnimationEvent<'_>) {
        self.state().shoots(event.raw());
    }

    /// The second clip of a strike is over.
    pub fn has_struck(&self, event: &AnimationEvent<'_>) {
        let (state, event) = (self.state(), event.raw());
        if state.awaits(event) {
            state.set_done(true);
            // SAFETY: an event lives while it is heard.
            unsafe { event.stop().write(1) };
            state.hears_no_more(STRIKE_OVER);
        }
    }

    /// A magazine sits in the gun: it is loaded, though the clip goes on.
    pub fn magazine_is_seated(&self, event: &AnimationEvent<'_>) {
        let (state, event) = (self.state(), event.raw());
        // SAFETY: an event lives while it is heard.
        let (object, domain) = unsafe { (read(event.object()), read(event.domain())) };
        if !state.hands.is_of(object) || domain != reload::SEATED {
            return;
        }
        // SAFETY: `from_raw`'s contract: only a magazine reload hears it.
        if unsafe { reload::is_stroke(state.hands, state.at) } {
            mechanism::commit_pump(state.hands.thread, state.hands.weapon.address());
        } else {
            state.fill();
        }
    }
}
