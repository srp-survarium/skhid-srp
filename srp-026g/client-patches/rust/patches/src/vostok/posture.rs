//! How a player stands and moves, in the game's memory, for patch 486 (posture): seven objects of the game's, whose clips draw
//! them, and five more for the parts of a jump. Which of them is the one now, and what it hears of the clips, is here, on the
//! match's own thread. The rule is game-core's.

use core::ffi::CStr;
use core::iter::successors;

use game_core::anomaly::Deed;
use game_core::gun::{Doing, Rule};
use game_core::modifiers::{Modifier, Modifiers};
use game_core::posture::{
    Body, ClipSpeed, Jump, Keys, Leap, Legs, Part, Posture, hurry, tries_to_sprint, way_to_die,
};

use super::artefact_hunt::RuleReader;
use super::context::Context;
use super::gun::{InHand, broken_arms};
use super::hearing::{self, CLIP_OVER, Hearer, INTERVAL_OVER};
use super::hook::{CallbackEntry, Thread};
use super::modifiers::KitModifiers;
use super::reload::AnimationEvent;
use super::saving::Saving;
use super::world::{Player, read};
use super::{stamina, walker, zones};
use crate::raw::{self, image, site};

/// A clip's jump leaves the ground, or lands.
const JUMP: &CStr = c"jump";
/// The state of a battery that is carried: 0x3018C0.
const CARRIED: u32 = 3;

/// A player or a bot, as what they stand in asks of them.
#[derive(Clone, Copy)]
pub(super) struct Mover<'t> {
    pub(super) player: raw::Player,
    pub(super) thread: &'t Thread,
}

/// What a player has in the hands.
enum Held<'t> {
    Gun(InHand<'t>),
    Battery(raw::VictoryItemCore),
}

impl<'t> Mover<'t> {
    /// # Safety
    /// `player` is live, on the thread that ticks them.
    pub(super) unsafe fn of(player: raw::Player, thread: &'t Thread) -> Self {
        Mover { player, thread }
    }

    fn held(&self) -> Option<Held<'t>> {
        // SAFETY: `of`'s contract: what a player holds is theirs, and is what its methods say.
        unsafe {
            let item = self.player.held_item()?;
            Some(match read(item.vtable()) {
                image::WEAPON_VTABLE | image::WEAPON_CORE_VTABLE => Held::Gun(InHand::of(Some(item.weapon()), self.thread)),
                image::VICTORY_ITEM_VTABLE | image::VICTORY_ITEM_CORE_VTABLE => Held::Battery(item.battery()),
                _ => panic!("posture: neither a gun nor a battery in the hands"),
            })
        }
    }

    pub(super) fn gun(&self) -> Option<InHand<'t>> {
        match self.held()? {
            Held::Gun(hands) => Some(hands),
            Held::Battery(_) => None,
        }
    }

    pub(super) fn controller(&self) -> raw::BulletCharacterController {
        // SAFETY: `of`'s contract: a player has its body in the physics world.
        unsafe { self.player.controller().and_then(|holder| holder.controller()) }.expect("posture: a player's body")
    }
}

impl Body for Mover<'_> {
    fn alive(&self) -> bool {
        // SAFETY: `Mover::of`'s contract.
        unsafe { read(self.player.alive()) != 0 }
    }

    fn keys(&self) -> Keys {
        // SAFETY: as above.
        Keys(unsafe { read(self.player.actions()) })
    }

    fn legs(&self) -> Legs {
        // SAFETY: as above.
        match unsafe { read(self.player.damage_model().expect("posture: a player's wounds").broken_legs()) } {
            0 => Legs::Both,
            2 => Legs::Neither,
            _ => Legs::One,
        }
    }

    fn broken_arms(&self) -> u8 {
        // SAFETY: as above.
        unsafe { broken_arms(self.player) }
    }

    fn has_headroom(&self) -> bool {
        // SAFETY: as above.
        unsafe { read(self.controller().can_stand()) != 0 }
    }

    fn on_ground(&self) -> bool {
        // SAFETY: as above.
        unsafe { walker::is_on_ground(self.controller()) }
    }

    fn is_tired(&self) -> bool {
        // SAFETY: as above.
        unsafe { read(self.player.stamina().tired()) != 0 }
    }

    fn has_stamina_to_jump(&self) -> bool {
        // SAFETY: as above.
        unsafe { stamina::can_jump(self.player.stamina(), self.thread) }
    }

    fn is_overburdened(&self) -> bool {
        // SAFETY: as above.
        unsafe {
            let weight = read(self.player.inventory().expect("posture: what a player has").carried_weight());
            stamina::is_overburdened(self.player.stamina(), weight, self.thread)
        }
    }

    fn stagger(&self) -> f32 {
        // SAFETY: as above.
        unsafe { read(self.player.stagger().value()) }
    }

    fn carries_a_prize(&self) -> bool {
        crate::artefact_hunt::may_not_sprint(&Player { this: self.player, thread: self.thread })
    }

    fn kit_forbids_sprint(&self) -> bool {
        // SAFETY: as above.
        unsafe { KitModifiers::of_player(self.player, self.thread) }.has(Modifier::MaxCarriedWeightUltimate)
    }

    fn hands_let_sprint(&self) -> bool {
        match self.held().expect("posture: empty hands") {
            Held::Gun(hands) => hands.can_sprint(),
            Held::Battery(_) => false,
        }
    }

    fn hands_let_jump(&self) -> bool {
        match self.held().expect("posture: empty hands") {
            Held::Gun(hands) => hands.can_jump(),
            // SAFETY: as above: a battery in the hands does something.
            Held::Battery(battery) => unsafe {
                read(battery.machine_current().expect("posture: what a battery does").kind()) == CARRIED
            },
        }
    }

    fn strikes(&self) -> bool {
        // SAFETY: as above.
        self.gun().is_some_and(|hands| unsafe { read(hands.state().id()) } == Doing::Strike as u32)
    }
}

/// The way who holds something stands and moves: it has a machine of its own for it, which goes on while it is in the hands.
#[derive(Clone, Copy)]
pub(super) struct Moves<'t> {
    at: raw::WeaponUserAnimationsSelector,
    mover: Mover<'t>,
}

/// What such a machine is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Now {
    In(Posture),
    /// The lobby's gun is only looked at.
    Shown,
}

impl Now {
    /// The lobby's comes after the others.
    fn at(index: usize) -> Now {
        match u8::try_from(index).ok().and_then(Posture::at) {
            Some(posture) => Now::In(posture),
            None => Now::Shown,
        }
    }
}

impl<'t> Moves<'t> {
    /// # Safety
    /// `at` is that of what a live player holds, on the thread that ticks them.
    pub(super) unsafe fn of(at: raw::WeaponUserAnimationsSelector, thread: &'t Thread) -> Self {
        // SAFETY: the caller's.
        unsafe { Moves { at, mover: Mover::of(at.player().expect("posture: whose"), thread) } }
    }

    fn states(&self) -> impl Iterator<Item = raw::PostureState> + use<> {
        // SAFETY: `of`'s contract: they are made with it.
        unsafe { successors(self.at.first_state(), |state| state.next()) }
    }

    fn state(&self) -> raw::PostureState {
        // SAFETY: as above.
        unsafe { self.at.state() }.expect("posture: one of a player's")
    }

    fn index(&self) -> usize {
        let now = self.state();
        self.states().position(|state| state == now).expect("posture: one of its own")
    }

    /// A tick of it.
    pub(super) fn go_on(&self) {
        let Now::In(now) = Now::at(self.index()) else { return };
        let next = if self.lets_go(now) { now.next(&self.mover) } else { None };
        if let Some(next) = next {
            self.end(Now::In(now));
            self.turn_to(self.states().nth(next as usize).expect("posture: one of the seven"));
        }
        let now = next.unwrap_or(now);
        if now == Posture::Jumps {
            self.leaping().go_on();
        }
        if let Some(hands) = self.mover.gun() {
            let aims = now.aims(&self.mover) && hands.can_aim();
            // SAFETY: `of`'s contract.
            unsafe {
                match (read(hands.weapon.aimed()) != 0, aims) {
                    (false, true) => raw::engine_gun_raise(Some(hands.weapon)),
                    (true, false) => raw::engine_gun_lower(Some(hands.weapon)),
                    _ => {}
                }
            }
        }
    }

    fn lets_go(&self, now: Posture) -> bool {
        match now {
            Posture::Jumps => self.leaping().lets_go(),
            _ => now.lets_go(&self.mover),
        }
    }

    fn turn_to(&self, state: raw::PostureState) {
        // SAFETY: `of`'s contract; it is one of its own.
        unsafe { self.at.set_state(Some(state)) };
        self.begin();
    }

    fn begin(&self) {
        let state = self.state();
        // SAFETY: `of`'s contract; a state has what its posture says.
        unsafe {
            match Now::at(self.index()) {
                Now::In(Posture::Stands | Posture::Runs) => {}
                Now::In(Posture::Sprints) => {
                    call(state.sprint_begins());
                    self.sprint(true);
                }
                Now::In(Posture::Jumps) => self.leaping().begin(),
                Now::In(Posture::Crouches | Posture::CrouchWalks) => self.mover.controller().effective_crouch().write(1),
                Now::In(Posture::Dead) => {
                    self.hear_a_death();
                    let ways = read(self.clips().death_count());
                    let mut seed = read(self.at.seed());
                    state.death().write(way_to_die(&mut seed, ways));
                    self.at.seed().write(seed);
                    state.puts_away().write(0);
                }
                Now::Shown => raw::engine_preview_begin(Some(state)),
            }
        }
    }

    fn end(&self, now: Now) {
        let state = self.state();
        // SAFETY: as in `begin`.
        unsafe {
            match now {
                Now::In(Posture::Stands | Posture::Runs) => {}
                Now::In(Posture::Sprints) => {
                    call(state.sprint_ends());
                    self.sprint(false);
                }
                Now::In(Posture::Jumps) => self.leaping().end(),
                Now::In(Posture::Crouches | Posture::CrouchWalks) => self.stand_up(),
                Now::In(Posture::Dead) => hearing::stop_listening(self.mover.player, CLIP_OVER, state.address()),
                Now::Shown => raw::engine_preview_end(Some(state)),
            }
        }
    }

    /// If there is room to.
    fn stand_up(&self) {
        if self.mover.has_headroom() {
            // SAFETY: `of`'s contract.
            unsafe { self.mover.controller().effective_crouch().write(0) };
        }
    }

    fn sprint(&self, sprints: bool) {
        // SAFETY: `of`'s contract.
        unsafe {
            self.mover.controller().sprints().write(sprints.into());
            self.mover.player.sprints().write(sprints.into());
        }
    }

    fn hear_a_death(&self) {
        let hearer = Hearer::method(super::posture_on_dead_entry(), self.state().address());
        // SAFETY: `of`'s contract; it stops listening when it ends.
        unsafe { hearing::listen(self.mover.player, CLIP_OVER, &hearer, 0) };
    }

    /// The one that dies has fallen: it can be put away.
    fn is_dead(&self, event: raw::AnimationCallbackParams) {
        // SAFETY: `of`'s contract; an event lives while it is heard, and a death is one of the set's: a world names any.
        unsafe {
            let (state, clips) = (self.state(), self.clips());
            let index = super::deserialize::death_animation(clips, read(state.death()).into());
            if read(event.clip()) == read(clips.deaths().add(index as usize)) {
                state.puts_away().write(1);
                event.stop().write(1);
            }
        }
    }

    fn clips(&self) -> raw::UserAnimations {
        // SAFETY: `of`'s contract.
        unsafe { self.at.clips() }.expect("posture: the clips of what is held")
    }

    fn leaping(&self) -> Leaping<'t> {
        let state = self.states().nth(Posture::Jumps as usize).expect("posture: one of the seven");
        // SAFETY: `of`'s contract: the fourth of the seven is a jump.
        Leaping { state, at: unsafe { state.jump() }, moves: *self }
    }

    /// A life begins, or something is taken in hand.
    fn start(&self, seed: u32) {
        // SAFETY: `of`'s contract. The dumper is a local, which the game's is given its methods and only writes what it finds.
        unsafe {
            let first = if self.mover.has_headroom() { self.at.upright() } else { self.at.crouching() };
            self.turn_to(first.expect("posture: the one a life begins in"));
            self.at.seed().write(seed);
            let mut found = raw::LegDumperStorage::zeroed();
            let found = found.handle();
            found.methods().write(image::LEG_DUMPER_METHODS);
            found.right_leg().write(1);
            raw::engine_dump_clips(Some(self.mover.player), found.address() as usize as *mut _);
            self.at.right_leg().write(read(found.right_leg()));
        }
    }

    fn listen(&self) {
        let hearer = Hearer::method(super::posture_on_step_entry(), self.at.address());
        // SAFETY: `of`'s contract; it stops when what is held is put away.
        unsafe { hearing::listen(self.mover.player, INTERVAL_OVER, &hearer, self.mover.player.address()) };
    }

    /// What is held is put away.
    fn stop(&self) {
        // SAFETY: `of`'s contract.
        unsafe {
            hearing::stop_listening(self.mover.player, INTERVAL_OVER, self.at.address());
            if self.at.state().is_some() {
                self.end(Now::at(self.index()));
                self.at.set_state(None);
            }
        }
    }

    fn save(&self, writer: Option<raw::BufferWriter>) {
        // SAFETY: `of`'s contract, and `writer` is the live one of the world the thread saves.
        unsafe {
            let to = |of| Saving::of(writer, of, self.mover.thread);
            let own = to(c"survarium::weapon_user_animations_selector");
            own.u32(c"m_random.seed()", read(self.at.seed()));
            own.bool(c"m_right_leg_is_supporting", read(self.at.right_leg()) != 0);
            let index = self.index();
            to(c"vostok::ai::fsm").u8(c"state_id", index as u8);
            match Now::at(index) {
                Now::In(Posture::Jumps) => self.leaping().save(writer),
                Now::In(Posture::Dead) => {
                    let (state, to) = (self.state(), to(c"survarium::player_logic_dead_state"));
                    to.bool(c"m_is_ready_to_be_deactivated", read(state.puts_away()) != 0);
                    to.u8(c"m_animation_index", read(state.death()));
                }
                _ => {}
            }
        }
    }

    /// It is as a world has it: what was before has ended.
    fn load(&self, from: &RuleReader<'_>) {
        let byte = || byte(from);
        // SAFETY: `of`'s contract.
        unsafe {
            self.at.seed().write(from.parse(|from| from.u32()).expect(ENDS));
            self.at.right_leg().write((byte() != 0).into());
            let state = self.states().nth(byte().into()).expect("posture: one of its own");
            self.at.set_state(Some(state));
            match Now::at(self.index()) {
                Now::In(Posture::Jumps) => self.leaping().load(from),
                Now::In(Posture::Dead) => {
                    state.puts_away().write((byte() != 0).into());
                    state.death().write(byte());
                    self.hear_a_death();
                }
                _ => {}
            }
        }
    }
}

const ENDS: &str = "posture: a world that ends in how one stands";

fn byte(from: &RuleReader<'_>) -> u8 {
    from.parse(|from| from.u8()).expect(ENDS)
}

/// Who hears of it, if anybody does.
///
/// # Safety
/// `event` is one of a live player's.
unsafe fn call(event: raw::Function0) {
    // SAFETY: the caller's.
    unsafe {
        if read(event.target()) != 0 {
            raw::engine_call_event(Some(event));
        }
    }
}

/// A jump, and whose. It has a machine of its own for its parts.
#[derive(Clone, Copy)]
struct Leaping<'t> {
    state: raw::PostureState,
    at: raw::JumpState,
    moves: Moves<'t>,
}

impl<'t> Leaping<'t> {
    fn player(&self) -> raw::Player {
        self.moves.mover.player
    }

    fn parts(&self) -> impl Iterator<Item = raw::JumpPart> + use<> {
        // SAFETY: `Moves::of`'s contract: they are made with it.
        unsafe { successors(self.at.first_part(), |part| part.next()) }
    }

    fn at(&self, at: raw::JumpPart) -> JumpPart<'t> {
        let is = self.parts().zip(Part::ALL).find(|&(part, _)| part == at).expect("posture: a part of a jump").1;
        JumpPart { at, is, jump: *self }
    }

    fn part(&self) -> JumpPart<'t> {
        // SAFETY: `Moves::of`'s contract: while one jumps, one of them goes on.
        self.at(unsafe { self.at.part() }.expect("posture: a part of a jump"))
    }

    fn turn_to(&self, part: Part) {
        let at = self.parts().nth(part as usize).expect("posture: a part of a jump");
        // SAFETY: `Moves::of`'s contract.
        unsafe { self.at.set_part(Some(at)) };
        JumpPart { at, is: part, jump: *self }.begin();
    }

    fn leap(&self) -> Leap {
        // SAFETY: `Moves::of`'s contract.
        let number = unsafe { read(self.at.leap()) };
        u8::try_from(number).ok().and_then(Leap::at).expect("posture: a way to jump")
    }

    fn from_right_leg(&self) -> bool {
        // SAFETY: `Moves::of`'s contract.
        unsafe { read(self.at.from_right_leg()) != 0 }
    }

    fn begin(&self) {
        let (mover, player) = (self.moves.mover, self.player());
        // SAFETY: `Moves::of`'s contract; a walked leap has the speed of its clip.
        unsafe {
            let speed = read(player.speed());
            // a long one at the game's share of the most a step goes (its setting `long_jump_speed_factor`, read at each
            // jump: 0x33706F), or faster
            let long = || speed >= mover.of_steps() * read(image::long_jump_setting().speed_factor()) && tries_to_sprint(&mover);
            let leap = Leap::of(mover.keys().way(), long);
            let jump = Jump::new(leap, read(self.moves.at.right_leg()) == 0, speed, || ClipSpeed {
                made_for: read(player.jump_speeds().add(leap as usize)),
                least: read(player.least_jump_speed()),
            });
            self.set(&jump);
            self.turn_to(Part::first(leap));
            if leap.is_long() {
                call(self.at.long_begins());
            }
        }
    }

    fn set(&self, jump: &Jump) {
        // SAFETY: `Moves::of`'s contract.
        unsafe {
            self.at.leap().write(jump.leap as u32);
            self.at.from_right_leg().write(jump.from_right_leg.into());
            self.at.on_the_spot().write(jump.on_the_spot);
            self.state.sprints().write(jump.leap.is_long().into());
        }
    }

    fn go_on(&self) {
        let part = self.part();
        if part.is_over()
            && let Some(next) = part.is.next()
        {
            part.end();
            self.turn_to(next);
        }
    }

    fn lets_go(&self) -> bool {
        Jump::lets_go(self.part().has_landed(), &self.moves.mover)
    }

    fn end(&self) {
        // SAFETY: `Moves::of`'s contract.
        unsafe {
            if read(self.state.sprints()) != 0 {
                call(self.at.long_ends());
            }
            self.land();
            self.part().end();
            self.at.set_part(None);
        }
    }

    fn land(&self) {
        // SAFETY: `Moves::of`'s contract.
        unsafe {
            self.player().jump().write(0);
            walker::land(self.moves.mover.controller());
        }
    }

    /// Off the ground: the clip moves them now.
    fn take_off(&self) {
        let (player, controller) = (self.player(), self.moves.mover.controller());
        // SAFETY: `Moves::of`'s contract; who hears a player leaves the list before it is gone.
        unsafe {
            stamina::jump(player.stamina(), self.moves.mover.thread);
            player.jump().write(self.leap() as u32);
            self.moves.stand_up();
            zones::tell(player, self.moves.mover.thread, Deed::Jump);
            controller.jumping().write(1);
        }
    }

    fn save(&self, writer: Option<raw::BufferWriter>) {
        // SAFETY: `Moves::save`'s.
        unsafe {
            let to = |of| Saving::of(writer, of, self.moves.mover.thread);
            let own = to(c"survarium::player_logic_stand_jump_state");
            own.u8(c"static_cast<u8>( m_jump_type )", self.leap() as u8);
            own.bool(c"m_from_right_leg", self.from_right_leg());
            own.f32(c"m_weight_for_on_site_animation", read(self.at.on_the_spot()));
            let part = self.part();
            to(c"vostok::ai::fsm").u8(c"state_id", part.is as u8);
            part.save(&to);
        }
    }

    fn load(&self, from: &RuleReader<'_>) {
        let byte = || byte(from);
        let leap = Leap::at(byte()).expect("posture: a way to jump");
        let from_right_leg = byte() != 0;
        self.set(&Jump { leap, from_right_leg, on_the_spot: from.parse(|from| from.f32()).expect(ENDS) });
        let part = self.parts().nth(byte().into()).expect("posture: a part of a jump");
        // SAFETY: `Moves::of`'s contract.
        unsafe { self.at.set_part(Some(part)) };
        self.at(part).load(from);
    }
}

/// A part of a jump.
struct JumpPart<'t> {
    at: raw::JumpPart,
    is: Part,
    jump: Leaping<'t>,
}

impl JumpPart<'_> {
    fn begin(&self) {
        // SAFETY: `Moves::of`'s contract; a part has what it says it is.
        unsafe {
            match self.is {
                Part::Prepare => {
                    self.at.prepared().write(0);
                    self.at.prepare_speed().write(self.hurried());
                }
                Part::Start => {
                    self.assign(self.at.clips(), None);
                    self.assign(self.at.sprint_clips(), None);
                    self.at.preface_over().write(0);
                    self.at.started().write(0);
                }
                Part::Land => {
                    self.jump.land();
                    self.at.landed().write(0);
                    self.at.over().write(0);
                    self.jump.state.sprints().write(self.jump.leap().is_long().into());
                }
                Part::ShortStart => {
                    self.assign(self.at.clips(), None);
                    self.at.over().write(0);
                }
                Part::ShortLand => {
                    self.jump.land();
                    self.at.landed().write(0);
                }
            }
        }
        self.listen();
    }

    /// What it hears while it goes on.
    fn listen(&self) {
        let ends = super::posture_on_clip_over_entry;
        let takes_off = super::posture_on_takes_off_entry;
        match self.is {
            Part::Prepare | Part::Land => self.hears(INTERVAL_OVER, ends()),
            Part::Start => {
                self.hears(INTERVAL_OVER, ends());
                self.hears(JUMP, takes_off());
            }
            Part::ShortStart => {
                self.hears(CLIP_OVER, ends());
                self.hears(JUMP, takes_off());
            }
            Part::ShortLand => {
                if !self.has_landed() {
                    self.hears(JUMP, super::posture_on_landed_entry());
                }
            }
        }
    }

    fn end(&self) {
        match self.is {
            Part::Prepare => {
                self.hears_no_more(INTERVAL_OVER);
                // SAFETY: `Moves::of`'s contract.
                unsafe { self.at.prepare_speed().write(1.0) };
            }
            Part::Start => {
                self.hears_no_more(JUMP);
                self.hears_no_more(INTERVAL_OVER);
            }
            Part::Land => self.hears_no_more(INTERVAL_OVER),
            Part::ShortStart => {
                self.hears_no_more(JUMP);
                self.hears_no_more(CLIP_OVER);
            }
            Part::ShortLand => {
                if !self.has_landed() {
                    self.hears_no_more(JUMP);
                }
            }
        }
    }

    fn hears(&self, channel: &'static CStr, entry: CallbackEntry<super::OrigJumpHears>) {
        // SAFETY: `Moves::of`'s contract; it stops listening when it ends.
        unsafe { hearing::listen(self.jump.player(), channel, &Hearer::method(entry, self.at.address()), 0) };
    }

    fn hears_no_more(&self, channel: &'static CStr) {
        // SAFETY: `Moves::of`'s contract.
        unsafe { hearing::stop_listening(self.jump.player(), channel, self.at.address()) };
    }

    /// Whether the next can come.
    fn is_over(&self) -> bool {
        // SAFETY: `Moves::of`'s contract; a part has what it says it is.
        unsafe {
            match self.is {
                Part::Prepare => read(self.at.prepared()) != 0,
                Part::Start => read(self.at.started()) != 0,
                Part::ShortStart => read(self.at.over()) != 0,
                Part::Land | Part::ShortLand => false,
            }
        }
    }

    /// The jump is over. A long one's landing says so when its clips are chosen again.
    fn has_landed(&self) -> bool {
        // SAFETY: `Moves::of`'s contract.
        unsafe { read(self.at.landed()) != 0 }
    }

    /// How fast the clip of the sprint goes on, to be at the leg they jump off with in time.
    fn hurried(&self) -> f32 {
        let (player, mut found) = (self.jump.player(), raw::IntervalDumperStorage::zeroed());
        // SAFETY: `Moves::of`'s contract. The dumper is a local of ours, which the game makes; it holds its clips until then.
        unsafe {
            let found = found.handle();
            raw::engine_make_interval_dumper(Some(found), Some(self.jump.moves.clips()), Some(player));
            raw::engine_dump_clips(Some(player), found.address() as usize as *mut _);
            for clip in 0..SPRINT_CLIPS {
                raw::engine_managed_release(found.clips().add(clip).cast());
            }
            // the setting is the game's own, which its startup.cfg changes (0x3375A3 reads it at each jump)
            hurry(read(found.left()), read(found.speed()), read(raw::image::jump_settings().prepare()))
        }
    }

    /// Whether the event is of the first of its clips, for who has them.
    ///
    /// # Safety
    /// `event` is alive.
    unsafe fn is_of(&self, event: raw::AnimationCallbackParams) -> bool {
        // SAFETY: the caller's, and `Moves::of`'s contract.
        unsafe { read(event.clip()) == read(self.at.clips().first()) }
    }

    /// # Safety
    /// `event` is alive.
    unsafe fn is_in(&self, event: raw::AnimationCallbackParams) -> bool {
        // SAFETY: as above.
        unsafe { self.is_of(event) && read(event.interval()) == read(self.at.interval()) }
    }

    fn clip_is_over(&self, event: raw::AnimationCallbackParams) {
        // SAFETY: an event lives while it is heard.
        unsafe {
            if read(event.of_user()) == 0 {
                return;
            }
            let over = match self.is {
                Part::Prepare => self.is_of(event).then(|| self.at.prepared()),
                Part::Start => self.is_in(event).then(|| self.at.started()),
                Part::Land => (self.is_of(event) || read(self.at.over()) != 0).then(|| self.at.over()),
                Part::ShortStart => self.is_of(event).then(|| self.at.over()),
                Part::ShortLand => panic!("posture: a short landing waits for no clip"),
            };
            if let Some(over) = over {
                over.write(1);
                event.stop().write(1);
            }
        }
    }

    fn takes_off(&self, event: raw::AnimationCallbackParams) {
        // SAFETY: an event lives while it is heard.
        unsafe {
            if read(event.of_user()) != 0 {
                self.jump.take_off();
                event.stop().write(0);
            }
        }
    }

    /// A short jump's: they stand again.
    fn lands(&self, event: raw::AnimationCallbackParams) {
        // SAFETY: an event lives while it is heard.
        unsafe {
            if read(event.of_user()) != 0 && self.is_in(event) {
                self.hears_no_more(JUMP);
                self.at.landed().write(1);
                event.stop().write(1);
            }
        }
    }

    fn save<'s>(&self, to: &impl Fn(&'static CStr) -> Saving<'s>) {
        // SAFETY: `Moves::of`'s contract; a part has what it says it is.
        unsafe {
            let base = to(c"survarium::jump_logic_base_state");
            base.u8(c"m_interval_id_to_wait_for", read(self.at.interval()));
            base.bool(c"m_is_jump_finished", self.has_landed());
            match self.is {
                Part::Prepare => {
                    let own = to(c"survarium::jump_logic_state_prepare");
                    own.f32(c"m_time_scale", read(self.at.prepare_speed()));
                    own.bool(c"m_prepare_interval_ended", read(self.at.prepared()) != 0);
                }
                Part::Start => {
                    let own = to(c"survarium::jump_logic_state_start");
                    own.bool(c"m_preface_interval_ended", read(self.at.preface_over()) != 0);
                    own.bool(c"m_jump_interval_ended", read(self.at.started()) != 0);
                }
                Part::Land => {
                    to(c"survarium::jump_logic_state_landing").bool(c"m_landing_interval_ended", read(self.at.over()) != 0);
                }
                Part::ShortStart => {
                    to(c"survarium::short_jump_start_state").bool(c"m_jump_animation_ended", read(self.at.over()) != 0);
                }
                Part::ShortLand => {}
            }
        }
    }

    /// It is as a world has it, which has no clips: they are those of its jump.
    fn load(&self, from: &RuleReader<'_>) {
        let flag = || u8::from(byte(from) != 0);
        let (leap, from_right_leg) = (self.jump.leap(), self.jump.from_right_leg());
        // SAFETY: `Moves::of`'s contract; a part has what it says it is.
        unsafe {
            self.at.interval().write(byte(from));
            self.at.landed().write(flag());
            let clips = match self.is {
                Part::Prepare => {
                    self.at.prepare_speed().write(from.parse(|from| from.f32()).expect(ENDS));
                    self.at.prepared().write(flag());
                    JumpClips::OfSprint(leap.sprint_clip())
                }
                Part::Start => {
                    self.at.preface_over().write(flag());
                    self.at.started().write(flag());
                    self.assign(self.at.sprint_clips(), Some(JumpClips::OfSprint(leap.sprint_clip())));
                    JumpClips::OfJump(leap.clip(from_right_leg))
                }
                Part::Land => {
                    self.at.over().write(flag());
                    JumpClips::OfJump(leap.clip(from_right_leg) + LANDS)
                }
                Part::ShortStart => {
                    self.at.over().write(flag());
                    JumpClips::OfJump(Leap::Up.clip(from_right_leg))
                }
                Part::ShortLand => JumpClips::OfJump(Leap::Up.clip(from_right_leg) + LANDS),
            };
            self.assign(self.at.clips(), Some(clips));
        }
        self.listen();
    }

    /// The part has these clips now, first and third person's, which it holds.
    ///
    /// # Safety
    /// `to` is a pair of its own.
    unsafe fn assign(&self, to: raw::AnimationsPair, clips: Option<JumpClips>) {
        let (set, mut pair) = (Some(self.jump.moves.clips()), raw::AnimationsPairStorage::zeroed());
        // SAFETY: the caller's; the local pair gives back what the game gave it.
        unsafe {
            let pair = pair.handle();
            match clips {
                None => {}
                Some(JumpClips::OfJump(clip)) => raw::engine_jump_clips(Some(pair), clip, set),
                Some(JumpClips::OfSprint(clip)) => raw::engine_sprint_clips(Some(pair), clip, set),
            }
            raw::engine_assign_clips(Some(to), Some(pair));
            for clip in [pair.third(), pair.first()] {
                raw::engine_managed_release(clip.cast());
            }
        }
    }
}

/// How many clips the look at a sprint's step holds.
const SPRINT_CLIPS: usize = 15;
/// A landing's clip comes so far after its start's.
const LANDS: u32 = 2;

/// Which of a set's clips.
enum JumpClips {
    OfJump(u32),
    OfSprint(u32),
}

/// How the user of what the game says stands and moves goes on.
pub fn tick(ctx: &mut Context<'_>) {
    // SAFETY: at tick's start EDI is the selector of what a player holds.
    unsafe { Moves::of(site::posture_tick::moves(ctx).expect("posture: whose"), ctx.thread()) }.go_on();
}

pub fn start(ctx: &mut Context<'_>) {
    use site::posture_start as at;
    // SAFETY: at set_first_state's start ESI is the selector of what a player takes in hand, and the time is on the stack.
    unsafe {
        let seed = read(at::arguments(ctx).expect("posture: when").seed());
        Moves::of(at::moves(ctx).expect("posture: whose"), ctx.thread()).start(seed);
    }
}

pub fn listen(ctx: &mut Context<'_>) {
    // SAFETY: at activate's start EDI is the selector of what a player holds.
    unsafe { Moves::of(site::posture_listen::moves(ctx).expect("posture: whose"), ctx.thread()) }.listen();
}

pub fn stop(ctx: &mut Context<'_>) {
    // SAFETY: where deactivate puts away its selector EBP is the clips of what a player holds.
    unsafe {
        let clips = site::posture_stop::clips(ctx).expect("posture: of what");
        Moves::of(clips.selector(), ctx.thread()).stop();
    }
}

pub fn save(ctx: &mut Context<'_>) {
    use site::posture_save as at;
    // SAFETY: at serialize's start ECX is the selector of what a player holds and EAX the writer of the world.
    unsafe { Moves::of(at::moves(ctx).expect("posture: whose"), ctx.thread()).save(at::writer(ctx)) };
}

pub fn load(ctx: &mut Context<'_>) {
    use site::posture_load as at;
    // SAFETY: where deserialize reads its selector EBP is the clips of what a player holds and EBX the reader of the world.
    unsafe {
        let clips = at::clips(ctx).expect("posture: of what");
        let from = RuleReader::from_raw(ctx.thread(), at::reader(ctx));
        Moves::of(clips.selector(), ctx.thread()).load(&from);
    }
}

/// The way one moves, which its clips tell of each step.
pub struct HearingMoves<'t> {
    at: raw::WeaponUserAnimationsSelector,
    _thread: &'t Thread,
}

impl<'t> HearingMoves<'t> {
    /// # Safety
    /// That of what a player holds, which stops listening before it is put away.
    pub(in crate::vostok) unsafe fn from_raw(thread: &'t Thread, at: Option<raw::WeaponUserAnimationsSelector>) -> Self {
        HearingMoves { at: at.expect("posture: who hears"), _thread: thread }
    }

    /// They stand on the other foot.
    pub fn steps(&self, event: &AnimationEvent<'_>) {
        let event = event.raw();
        // SAFETY: `from_raw`'s contract; an event lives while it is heard.
        unsafe {
            if read(event.of_user()) != 0 {
                self.at.right_leg().write((read(event.interval()) != 0).into());
            }
        }
    }
}

/// A death, which its clip tells that it is over.
pub struct HearingPosture<'t> {
    state: raw::PostureState,
    thread: &'t Thread,
}

impl<'t> HearingPosture<'t> {
    /// # Safety
    /// The one of what a player holds, which stops listening when it ends.
    pub(in crate::vostok) unsafe fn from_raw(thread: &'t Thread, state: Option<raw::PostureState>) -> Self {
        HearingPosture { state: state.expect("posture: who hears"), thread }
    }

    pub fn is_dead(&self, event: &AnimationEvent<'_>) {
        // SAFETY: `from_raw`'s contract: it is the one now.
        unsafe { Moves::of(self.state.moves().expect("posture: whose"), self.thread) }.is_dead(event.raw());
    }
}

/// A part of a jump, which its clips tell something.
pub struct HearingPart<'t> {
    part: raw::JumpPart,
    thread: &'t Thread,
}

impl<'t> HearingPart<'t> {
    /// # Safety
    /// A part of the jump a player is in, which stops listening when it ends.
    pub(in crate::vostok) unsafe fn from_raw(thread: &'t Thread, part: Option<raw::JumpPart>) -> Self {
        HearingPart { part: part.expect("posture: who hears"), thread }
    }

    fn part(&self) -> JumpPart<'t> {
        // SAFETY: `from_raw`'s contract.
        let moves = unsafe {
            let jump = self.part.jump().expect("posture: a part of what");
            Moves::of(jump.moves().expect("posture: whose"), self.thread)
        };
        moves.leaping().at(self.part)
    }

    pub fn clip_is_over(&self, event: &AnimationEvent<'_>) {
        self.part().clip_is_over(event.raw());
    }

    pub fn takes_off(&self, event: &AnimationEvent<'_>) {
        self.part().takes_off(event.raw());
    }

    pub fn lands(&self, event: &AnimationEvent<'_>) {
        self.part().lands(event.raw());
    }
}
