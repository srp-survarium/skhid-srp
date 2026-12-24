//! A gun's life in the game's memory, for patch 484 (gun_life): it comes to somebody, is taken up, shows, shoots, waits for a
//! sprint's clip, goes out of the hand, and a world has it. All of it is on the match's own thread. The rule is game-core's;
//! the clips, the sounds and the machine's states are the game's objects, told here what happens.

use core::ffi::{CStr, c_void};
use core::ptr::null;

use engine_math::{GameTime, Vec3};
use game_core::breath::Breath;
use game_core::gun::{burdens, is_held, one_of, worn};
use game_core::scatter::Eyes;
use game_core::spread::{Eased, Movement, Spread};

use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::gun::{InHand, NO_SPRINT, broken_arms, load as load_gun, make, rounds, stack, states, take};
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::saving::Saving;
use super::world::{floats, read};
use super::{breath, flamethrower, loop_audio, mechanism, recoil, second_sight, spread, walker};
use crate::raw::{self, site};
use crate::second_sights;

/// A gun's shell flies out: the game has a listener for it that does nothing.
const SHELL: &CStr = c"shell_extraction";
/// A clip of its user's is over.
const CLIP_OVER: &CStr = c"\x03";

const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// Who hears of an event: a function, bound as its manager has it, and what it is found by among those who listen.
pub(super) struct Hearer {
    pub(super) manager: u32,
    pub(super) method: [u32; 3],
    pub(super) key: u32,
}

impl InHand<'_> {
    /// Its user's clips tell of an event, of one object's alone if `domain` says which.
    pub(super) fn listen(&self, channel: &'static CStr, hearer: &Hearer, domain: u32) {
        let mut functor = raw::EventFunctorStorage::zeroed();
        let mut resource = raw::EventResourceStorage::zeroed();
        // SAFETY: `of`'s contract. The game copies the functor, whose manager is tagged 1: its buffer is plain bytes. The
        // gun stops listening before it leaves its user.
        unsafe {
            let made = functor.handle();
            made.manager().write(hearer.manager | 1);
            for (to, word) in [made.buffer().function(), made.buffer().adjust(), made.buffer().object()].into_iter().zip(hearer.method) {
                to.write(word);
            }
            let (channels, key) = (Some(self.user.event_channels()), hearer.key as usize as *const c_void);
            raw::engine_subscribe_event_channel(channels, channel.as_ptr().cast(), Some(made), key, resource.handle().resource(), domain);
        }
    }

    pub(super) fn stop_listening(&self, channel: &'static CStr, key: u32) {
        let (channel, key) = (channel.as_ptr().cast(), key as usize as *const c_void);
        // SAFETY: `of`'s contract.
        unsafe { raw::engine_unsubscribe_event_channel(channel, Some(self.user.event_channels()), key) };
    }

    /// It waits for the clip its user's arms begin a sprint with to be over.
    fn wait_for_sprint(&self) {
        let key = self.weapon.address();
        let hearer = Hearer { manager: raw::image::SPRINT_ENDED_FUNCTOR, method: [raw::image::SPRINT_ENDED, 0, key], key };
        self.listen(CLIP_OVER, &hearer, self.user.address());
    }

    fn wait_no_more(&self) {
        // SAFETY: `of`'s contract.
        unsafe {
            if read(self.weapon.state_5ec()) != NO_SPRINT {
                self.weapon.state_5ec().write(NO_SPRINT);
                self.stop_listening(CLIP_OVER, self.weapon.address());
            }
        }
    }

    /// Its user's kit, if what it does to their speed counts in it.
    fn burdened(&self) -> Option<KitModifiers<'_>> {
        // SAFETY: `of`'s contract.
        unsafe {
            let kit = KitModifiers::of_player(self.user, self.thread);
            burdens(&kit, read(self.weapon.burden().value())).then_some(kit)
        }
    }

    fn burden(&self) {
        if let Some(kit) = self.burdened() {
            // SAFETY: `of`'s contract.
            kit.link(unsafe { self.weapon.burden() });
        }
    }

    /// It does this now, or nothing.
    pub(super) fn turn_to(&self, state: Option<raw::WeaponState>) {
        // SAFETY: `of`'s contract.
        if unsafe { self.weapon.state() }.is_some() {
            self.action().end();
        }
        // SAFETY: as above.
        unsafe { self.weapon.set_state(state) };
        if state.is_some() {
            self.action().begin();
        }
    }

    /// It shoots once.
    pub(super) fn shoot(&self, event: raw::AnimationCallbackParams) {
        let InHand { weapon, thread, .. } = *self;
        // SAFETY: `of`'s contract: it has ammunition; an event lives while it is heard.
        unsafe {
            // the dead do not: the original writes that to its log, and goes on
            if read(self.user.alive()) == 0 {
                return;
            }
            let now = GameTime(read(event.time()));
            let [rx, ry, rz, _, _, _, _, _, fx, fy, fz, _, x, y, z, _] = floats(self.user.eye());
            let eyes = Eyes { right: Vec3::new(rx, ry, rz), forward: Vec3::new(fx, fy, fz) };
            let shot = spread::shot(weapon, thread, &eyes);
            let ammunition = weapon.retained_ammo().expect("gun: ammunition").ammo_data();
            let pellets = read(ammunition.pellets());
            for pellet in 0..pellets {
                if flamethrower::shoots(thread, weapon, now.0) {
                    break;
                }
                let speed = mechanism::muzzle_speed(thread, weapon, read(ammunition.muzzle_speed()));
                let velocity = (spread::pellet(weapon, shot) * speed).to_array();
                raw::engine_emit_bullet(
                    Some(weapon),
                    weapon.bullet_manager(),
                    [x, y, z].as_ptr(),
                    velocity.as_ptr(),
                    ammunition.address() as usize as *const c_void,
                    now.0,
                    weapon.initiator(),
                    weapon.receiver().map_or(0, |receiver| receiver.address()) as usize as *mut c_void,
                    pellet.into(),
                );
            }
            mechanism::has_shot(thread, weapon);
            let mut inside = rounds(weapon);
            inside.shoot(&make(weapon));
            weapon.loaded().write(inside.loaded);
            weapon.chamber().write(u8::from(inside.chambered));

            raw::engine_gun_flash(Some(weapon), Some(event));
            crate::recoil::shoot(thread, recoil::Shooting::of(weapon, thread, now));
            spread::fire(weapon, thread, now);
            raw::engine_has_fired(weapon.initiator(), pellets.into());
            let item = weapon.item();
            item.condition().write(worn(read(item.condition()), read(item.wear_of_shot())));
        }
    }
}

/// It is somebody's now, or nobody's: their numbers are its.
pub fn give(ctx: &mut Context<'_>) {
    use site::gun_give as at;
    // SAFETY: at set_user's start ECX is a live gun and who has it is on the stack. Its clips are told next, by the game: EAX
    // is the gun.
    unsafe {
        let weapon = at::weapon(ctx).expect("gun: which");
        let user = at::arguments(ctx).expect("gun: whose").user();
        weapon.set_user(user);
        weapon.set_initiator(user.map(|user| user.bullet_owner()));
        weapon.set_receiver(user.map(|user| user.hit_receiver()));
        belong(weapon, user);
        ctx.set_reg(Reg::Eax, weapon.address());
    }
}

/// Its spread and its breath are of its user's numbers.
///
/// # Safety
/// `weapon` is live, on the thread that ticks it, and `user` as long as it has them.
unsafe fn belong(weapon: raw::Weapon, user: Option<raw::Player>) {
    // SAFETY: the caller's.
    unsafe {
        weapon.spread().set_character(user.map(|user| user.character_dispersion()));
        weapon.spread().set_influence(user.map(|user| user.dispersion_influence()));
        breath::give(weapon, user);
    }
}

/// It is taken up, or its user begins a life with it.
pub fn start(ctx: &mut Context<'_>) {
    // SAFETY: at initialize's start ECX is a gun somebody was given.
    unsafe {
        let hands = InHand::of(site::gun_start::weapon(ctx), ctx.thread());
        let weapon = hands.weapon;
        weapon.aimed().write(0);
        spread::write_eased(weapon.zoom(), &Eased { value: 0.0, from: 0.0, to: 0.0, lasts: 0.0, began: GameTime::NEVER });
        weapon.state_5ec().write(NO_SPRINT);
        weapon.auto_reload().write(0);
        weapon.set_state(weapon.first_state());
        hands.action().begin();
        take(weapon, read(weapon.ammo_selected()));
        if read(weapon.load_on_initialize()) != 0 {
            load_gun(weapon, |rounds, make, from| rounds.ready(make, from));
            weapon.load_on_initialize().write(0);
        }
        let now = GameTime(read(hands.user.time()));
        raw::engine_clips_start(weapon.user_animations(), now.0);
        spread::start(weapon, broken_arms(hands.user), hands.thread, now);
        recoil::start(weapon, now);
        weapon.last_tick().write(now.0);
        hands.burden();
        weapon.ammo_switch_time().write(GameTime::NEVER.0);
        weapon.next_ammo().write(read(weapon.ammo_selected()));
    }
}

/// It shows in its user's hands.
pub fn show(ctx: &mut Context<'_>) {
    use site::gun_show as at;
    // SAFETY: at activate's start ECX is a gun in somebody's hands and the flag is on the stack.
    unsafe {
        let hands = InHand::of(at::weapon(ctx), ctx.thread());
        let weapon = hands.weapon;
        let nobody = Hearer { manager: raw::image::SHELL_FUNCTOR, method: [raw::image::NO_SHELL, 0, 0], key: weapon.address() };
        hands.listen(SHELL, &nobody, 0);
        raw::engine_clips_listen(weapon.user_animations(), weapon.hands().cast());
        raw::engine_gun_put_at(Some(weapon), IDENTITY.as_ptr());
        raw::engine_gun_show(Some(weapon), read(at::arguments(ctx).expect("gun: how it shows").flag()));
    }
}

/// It goes out of the hand, and from its user too if the flag says so.
pub fn put_away(ctx: &mut Context<'_>) {
    use site::gun_put_away as at;
    // SAFETY: at deactivate's start ECX is a gun in somebody's hands and the flag is on the stack. Its clips go next, by the
    // game: ECX is they, EAX their methods, EDX the flag.
    unsafe {
        let hands = InHand::of(at::weapon(ctx), ctx.thread());
        let (weapon, thread) = (hands.weapon, hands.thread);
        let flag = read(at::arguments(ctx).expect("gun: how it goes").flag());
        if let Some((holder, _)) = second_sight::holder(thread, weapon) {
            second_sights::put_away(thread, &holder);
        }
        mechanism::put_away(thread, weapon);
        loop_audio::put_away(thread, weapon);

        hands.stop_listening(SHELL, weapon.address());
        raw::engine_gun_hide(Some(weapon), flag);
        hands.wait_no_more();
        hands.turn_to(None);
        if let Some(kit) = hands.burdened() {
            kit.unlink(weapon.burden());
        }
        if flag as u8 != 0 {
            belong(weapon, None);
            weapon.set_user(None);
        }
        let clips = weapon.user_animations().expect("gun: its user's clips");
        ctx.set_reg(Reg::Eax, read(clips.vtable()));
        ctx.set_reg(Reg::Ecx, clips.address());
        ctx.set_reg(Reg::Edx, flag);
    }
}

/// Whether another can be taken up in its place.
pub fn is_away(ctx: &mut Context<'_>) {
    // SAFETY: at is_ready_to_be_deactivated's start ECX is a gun in somebody's hands.
    let answer = unsafe {
        let weapon = site::gun_is_away::weapon(ctx).expect("gun: which");
        let posture = weapon.user_animations().and_then(|clips| clips.posture()).expect("gun: how its user stands");
        read(weapon.state().expect("gun: what it does").is_away()) != 0 && read(posture.puts_away()) != 0
    };
    ctx.set_reg(Reg::Eax, u32::from(answer));
}

/// Whether somebody's arms hold it.
pub fn is_usable(ctx: &mut Context<'_>) {
    use site::gun_is_usable as at;
    // SAFETY: at could_be_used's start ECX is a live gun and a live player is on the stack.
    let answer = unsafe {
        let weapon = at::weapon(ctx).expect("gun: which");
        let user = at::arguments(ctx).and_then(|told| told.user()).expect("gun: whose arms");
        is_held(read(weapon.double_handed()) != 0, broken_arms(user))
    };
    ctx.set_reg(Reg::Eax, u32::from(answer));
}

/// Whether its user sprints, arms and all.
pub fn is_sprinting(ctx: &mut Context<'_>) {
    // SAFETY: at is_sprinting's start ECX is a gun in the hands of a player.
    let hands = unsafe { InHand::of(site::gun_is_sprinting::weapon(ctx), ctx.thread()) };
    let answer = hands.user().is_sprinting(&hands);
    ctx.set_reg(Reg::Eax, u32::from(answer));
}

/// Its user dies.
pub fn user_dies(ctx: &mut Context<'_>) {
    // SAFETY: at on_player_death's start ECX is the item in a live gun.
    unsafe {
        let item = site::gun_user_dies::item(ctx).expect("gun: which");
        if !stack(item).stacks {
            item.condition().write(worn(read(item.condition()), read(item.wear_of_death())));
        }
        let weapon = item.active_object().weapon();
        if weapon.user().is_none() {
            return;
        }
        let hands = InHand::of(Some(weapon), ctx.thread());
        let idle = weapon.idle_state().state();
        if weapon.state() != idle {
            hands.turn_to(idle);
        }
        weapon.auto_reload().write(0);
        if read(weapon.aimed()) != 0 {
            raw::engine_gun_lower(Some(weapon));
        }
        hands.wait_no_more();
        if hands.user().movement == Movement::Jump {
            hands.user.jump().write(0);
            walker::land(hands.user.controller().and_then(|holder| holder.controller()).expect("gun: who jumped"));
        }
    }
}

/// Its user begins to sprint: it waits for one of the clips of that.
pub fn await_sprint(ctx: &mut Context<'_>) {
    // SAFETY: at set_sprint_animation_to_wait_for's start a gun in the hands of a player and which clip are on the stack.
    unsafe {
        let told = site::gun_awaits::arguments(ctx).expect("gun: what it waits for");
        let hands = InHand::of(told.weapon(), ctx.thread());
        if read(hands.weapon.state_5ec()) == NO_SPRINT {
            hands.wait_for_sprint();
        }
        hands.weapon.state_5ec().write(read(told.clip()));
    }
}

/// A clip of its user's is over: the one it waits for, unless they sprint already.
pub fn sprint_over(ctx: &mut Context<'_>) {
    use site::gun_sprint_over as at;
    // SAFETY: at on_sprint_animation_ended's start ECX is a gun that waits, in the hands of a player, and the event is on the
    // stack. A set has the clips of each way to sprint.
    unsafe {
        let hands = InHand::of(at::weapon(ctx), ctx.thread());
        let event = at::arguments(ctx).and_then(|told| told.event()).expect("gun: which clip");
        let clips = hands.weapon.user_animations().and_then(|clips| clips.clips()).expect("gun: its user's clips");
        let awaited = read(clips.sprints().add(read(hands.weapon.state_5ec()) as usize));
        if read(event.clip()) == awaited && !hands.user().sprints {
            event.stop().write(1);
            hands.wait_no_more();
        }
    }
    ctx.set_reg(Reg::Eax, 0);
}

/// A world is written: what it has of a gun.
pub fn save(ctx: &mut Context<'_>) {
    use site::gun_save as at;
    // SAFETY: at serialize's start ECX is a live gun, and the world's writer and what the gun's parts are given with it are on
    // the stack.
    unsafe {
        let weapon = at::weapon(ctx).expect("gun: which");
        let told = at::arguments(ctx).expect("gun: where it is saved");
        let (thread, writer, effects) = (ctx.thread(), told.writer(), told.effects());
        let context = effects.map_or(null(), |effects| effects.address() as usize as *const c_void);
        raw::engine_item_save(Some(weapon.item()), writer, context);
        let to = Saving::of(writer, c"survarium::weapon_core", thread);
        to.u32(c"m_random_generator", read(weapon.random_state()));
        to.u32(c"m_last_tick_time_in_ms", read(weapon.last_tick()));
        to.bool(c"m_load_ammo_on_next_activate", read(weapon.load_on_initialize()) != 0);
        to.u8(c"m_ammo_in_magazine", read(weapon.loaded()));
        to.u8(c"m_fire_queue_type", read(weapon.fire_queue()));
        to.u8(c"m_current_ammo_id", read(weapon.ammo_selected()));
        mechanism::save(thread, weapon, &to);
        if read(weapon.has_chamber()) != 0 {
            to.bool(c"m_is_round_chambered", read(weapon.chamber()) != 0);
        }
        if weapon.user().is_none() {
            return;
        }
        if read(weapon.ammo_count()) >= 2 {
            let at = GameTime(read(weapon.ammo_switch_time()));
            to.time(c"m_ammo_switch_time_in_ms", at);
            if at != GameTime::NEVER {
                to.u8(c"m_next_ammo_id", read(weapon.next_ammo()));
            }
        }
        recoil::save(weapon, &to, |id| crate::recoil::streak(thread, id));
        spread::save(weapon, &to);
        let aimed = read(weapon.aimed()) != 0;
        to.bool(c"m_aimed", aimed);
        spread::save_eased(&to, &spread::read_eased(weapon.zoom()));
        if aimed {
            breath::save(weapon, &to);
        }
        to.u8(c"m_sprint_animation_to_wait_for", read(weapon.state_5ec()) as u8);
        to.bool(c"m_need_to_auto_reload", read(weapon.auto_reload()) != 0);
        let state = weapon.state();
        let index = states(weapon).position(|one| Some(one) == state).expect("gun: one of its states");
        to.u8(c"state_id", index as u8);
        InHand::of(Some(weapon), thread).action().save(writer, effects);
        raw::engine_clips_save(weapon.user_animations(), writer, context);
    }
}

/// What a world has of any gun,
struct Saved {
    random: u32,
    last_tick: u32,
    loads: bool,
    loaded: u8,
    fire_queue: u8,
    kind: u8,
}

impl Saved {
    fn parse(from: &mut Reader<'_>) -> Option<Saved> {
        Some(Saved {
            random: from.u32()?,
            last_tick: from.u32()?,
            loads: from.u8()? != 0,
            loaded: from.u8()?,
            fire_queue: from.u8()?,
            kind: from.u8()?,
        })
    }
}

/// and of one that is somebody's.
struct SavedInHand {
    /// Of a gun that takes more than one kind of ammunition: when it changes to which.
    choice: Option<(GameTime, Option<u8>)>,
    recoil: recoil::Saved,
    spread: Spread,
    zoom: Eased,
    /// Of one at the eye.
    breath: Option<Breath>,
    sprint: u8,
    loads_itself: bool,
    state: u8,
}

impl SavedInHand {
    fn parse(from: &mut Reader<'_>, kinds: u8) -> Option<SavedInHand> {
        let choice = if kinds >= 2 {
            let at = GameTime(from.u32()?);
            Some((at, if at == GameTime::NEVER { None } else { Some(from.u8()?) }))
        } else {
            None
        };
        let (recoil, spread) = (recoil::saved(from)?, spread::saved(from)?);
        let aimed = from.u8()? != 0;
        Some(SavedInHand {
            choice,
            recoil,
            spread,
            zoom: spread::saved_eased(from)?,
            breath: if aimed { Some(breath::saved(from)?) } else { None },
            sprint: from.u8()?,
            loads_itself: from.u8()? != 0,
            state: from.u8()?,
        })
    }
}

/// A gun is as a world has it.
pub fn load(ctx: &mut Context<'_>) {
    use site::gun_load as at;
    const ENDS: &str = "gun: a world that ends in one";
    // SAFETY: at deserialize's start ECX is a live gun, and the world's reader and what the gun's parts are given with it are
    // on the stack.
    unsafe {
        let weapon = at::weapon(ctx).expect("gun: which");
        let told = at::arguments(ctx).expect("gun: where it is saved");
        let (thread, reader) = (ctx.thread(), told.reader());
        let context = read(told.context()) as usize as *const c_void;
        let second = told.effects().map_or(null(), |effects| effects.address() as usize as *const c_void);
        let from = RuleReader::from_raw(thread, reader);
        raw::engine_item_load(Some(weapon.item()), reader, second, context);

        let saved = from.parse(Saved::parse).expect(ENDS);
        weapon.random_state().write(saved.random);
        weapon.last_tick().write(saved.last_tick);
        weapon.load_on_initialize().write(u8::from(saved.loads));
        weapon.loaded().write(saved.loaded.min(read(weapon.capacity())));
        weapon.fire_queue().write(one_of(saved.fire_queue, read(weapon.fire_queue_count())));
        let kinds = read(weapon.ammo_count());
        let kind = one_of(saved.kind, kinds);
        weapon.ammo_selected().write(kind);
        take(weapon, kind);
        mechanism::load(thread, weapon, &from);
        if read(weapon.has_chamber()) != 0 {
            let chambered = from.parse(|from| from.u8()).expect(ENDS) != 0;
            weapon.chamber().write(u8::from(chambered));
        }
        if weapon.user().is_none() {
            return;
        }

        let hands = InHand::of(Some(weapon), thread);
        let saved = from.parse(|from| SavedInHand::parse(from, kinds)).expect(ENDS);
        if let Some((at, next)) = saved.choice {
            weapon.ammo_switch_time().write(at.0);
            weapon.next_ammo().write(next.map_or(kind, |next| one_of(next, kinds)));
        }
        if let Some((id, streak)) = recoil::load(weapon, &saved.recoil) {
            crate::recoil::set_streak(thread, id, streak);
        }
        spread::load(weapon, &saved.spread);
        spread::write_eased(weapon.zoom(), &saved.zoom);
        weapon.aimed().write(u8::from(saved.breath.is_some()));
        if let Some(breath) = &saved.breath {
            breath::load(weapon, breath);
        }
        weapon.state_5ec().write(saved.sprint.into());
        if u32::from(saved.sprint) != NO_SPRINT {
            hands.wait_for_sprint();
        }
        weapon.auto_reload().write(u8::from(saved.loads_itself));
        weapon.set_state(states(weapon).nth(saved.state.into()));
        hands.action().load_from(&from, told.effects());
        raw::engine_clips_load(weapon.user_animations(), reader, second, context);
        hands.burden();
    }
}
