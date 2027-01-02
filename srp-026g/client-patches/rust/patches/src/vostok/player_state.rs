//! A player's part of a world, for patch 520 (player_state): what a world keeps of them, in the game's order and bytes, and
//! how they become what it has. On the match's own thread.

use engine_math::GameTime as Time;
use match_state::players::head::ActiveIx;

use super::artefact_hunt::RuleReader;
use super::carry_runtime;
use super::context::Context;
use super::modifiers::KitModifiers;
use super::parse::Reader;
use super::player_kept;
use super::player_life;
use super::player_rows::Head;
use super::player_tick::FOR_ANOTHER;
use super::saving::Saving;
use super::supplies::{Supplies, object_of};
use super::world::{Player, floats, read, write_floats};
use super::{body, stamina, walker, zones};
use crate::frame::to_physics;
use crate::raw::{self, site};

/// No object, in place of its number.
const NONE: u8 = 0xFF;

/// What a world has of a player's own effects and of the hits shown on them: the effects' time and two empty lists, each
/// a u32.
const EFFECTS_BYTES: usize = 12;

/// The memory a world has for the tree of a player's clips.
const CLIPS_SIZE: u32 = 0x7000;

/// What a player has for whom their clips tell of what comes in them.
const LISTENERS_SIZE: u32 = 0xA00;

/// A world that is saved, and whose part comes next.
pub struct Writing<'t> {
    pub player: Player<'t>,
    writer: raw::BufferWriter,
    /// What a game writes for itself alone, of what is seen and heard.
    own: Option<raw::BufferWriter>,
    clips: *mut u8,
    kept: raw::TreeSlot,
}

impl<'t> Writing<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Writing<'t> {
        use site::player_state_save as at;
        // SAFETY: at serialize's start ECX is a live player, and what they are saved to is on the stack.
        unsafe {
            let told = at::arguments(ctx).expect("state: serialize's arguments");
            Writing {
                player: Player::of(ctx, at::player(ctx)).expect("state: who is saved"),
                writer: told.writer().expect("state: a world"),
                own: told.own(),
                clips: told.clips(),
                kept: told.kept().expect("state: where their clips are kept"),
            }
        }
    }

    /// The world's writer of their state: for who holds what was written against rows (`player_rows`).
    pub(super) fn writer(&self) -> raw::BufferWriter {
        self.writer
    }

    /// Another patch's record.
    pub fn bytes(&self, bytes: &[u8]) {
        carry_runtime::write_bytes(self.writer, bytes);
    }

    /// The head of their state, from what they own to the end of their inventory's header, as the game's writers write it.
    /// It is rows of the match's state (`player_rows`, which gathers it and takes what is written here out of the state
    /// again), so only what the game's own writers of both streams write is written: what this game keeps of their effects
    /// and of a battery they carry for itself, at its place among the game's own, and with it their part of a world. With
    /// `whole` every value is written as a world has it, behind their kits and their pickup record: the head the state
    /// had before it was rows, for who holds the rows against it. Says where the record of a battery they carry begins
    /// in the writer's bytes.
    pub(super) fn head(&self, whole: bool) -> Option<usize> {
        let (player, thread, writer) = (self.player.this, self.player.thread(), Some(self.writer));
        // SAFETY: a live player with all that is theirs, and the writers of the world that the thread saves.
        unsafe {
            let to = Saving::of(writer, c"player", thread);
            if whole {
                for item in items(player) {
                    to.u32(c"condition_or_stack", read(item.condition_or_stack()));
                }
                to.bool(c"m_is_alive", read(player.alive()) != 0);
                to.bool(c"m_has_to_die", read(player.pending_death()) != 0);
                to.bool(c"m_need_to_select_animations", read(player.need_to_select_animations()) != 0);
                to.f32(c"m_look_pitch", read(player.look_pitch()));
                to.f32(c"m_rotation_y", read(player.yaw()));
                to.u32(c"rotation", read(player.input_rotation()));
                to.u32(c"actions_mask", read(player.actions()));
            }

            raw::engine_effects_save(Some(player.effects()), writer, self.own);
            if let Some(own) = self.own {
                self.shown_effects(own);
            }
            raw::engine_presenter_saves(player.own_presenter(), writer, self.own);

            let supplies = Supplies::of(player.inventory(), thread);
            if !whole {
                return supplies.save_carried(writer, self.own);
            }
            for object in [player.held_item(), player.pending_item()] {
                to.u8(c"active_object", object.map_or(NONE, |object| read(object.object_id())));
            }
            stamina::write(Some(player.stamina()), thread, writer);
            supplies.save_header(writer, self.own)
        }
    }

    /// What the game itself keeps of them behind their head: their items, and the rest.
    pub fn rest(&self) {
        let (player, thread, writer) = (self.player.this, self.player.thread(), Some(self.writer));
        // SAFETY: a live player with all that is theirs, and the writers of the world that the thread saves.
        unsafe {
            let to = Saving::of(writer, c"player", thread);
            Supplies::of(player.inventory(), thread).save_items(writer, self.own);
            self.keep_clips();
            to.u8(c"m_jump_type", read(player.jump()) as u8);
            to.f32(c"m_linear_horizontal_speed", read(player.speed()));
            body::write(player.damage_model(), thread, writer, self.own);

            let user = player.use_user();
            to.bool(c"serialize_user_data", user.used().is_some());
            if user.used().is_some() {
                to.u32(c"start_using_time_ms", read(user.started()));
                to.floats(c"head_offset", floats::<3>(user.offset()));
                to.floats(c"use_point", floats::<3>(user.point()));
                to.f32(c"current_progress", read(user.progress()));
            }

            to.u32(c"m_inserted_time_in_ms", read(player.spawned()));
            if self.player.alive() {
                walker::write(player_life::controller(player), writer);
            }
            to.u32(c"m_spotted_time_left_in_ms", read(player.spotted_time()));
            to.u32(c"m_time_left_to_try_spot_in_ms", read(player.spots_for()));
            to.f32(c"m_stagger_speed_modifier.modifier_value()", read(player.stagger().value()));
            let hits = hits(player);
            to.u32(c"m_recent_hits.size()", hits.clone().count() as u32);
            for hit in hits {
                to.u32(c"timestamp", read(hit.time()));
                to.f32(c"stopping_speed", read(hit.stopping()));
            }
            to.bool(c"m_respawn_disabled", read(player.respawn_disabled()) != 0);
        }
    }

    /// Who shows their effects to this game, with how long what it writes is: a load that has another does not read it.
    ///
    /// # Safety
    /// `own` is the live writer of what this game keeps for itself, and the player is live.
    unsafe fn shown_effects(&self, own: raw::BufferWriter) {
        // SAFETY: the caller's; the packet of a writer lives as long as it does, and has what was written.
        unsafe {
            let to = Saving::of(Some(own), c"player", self.player.thread());
            let shown = self.player.this.shown_by();
            to.bool(c"has_effects_presenter", shown.is_some());
            let Some(shown) = shown else { return };
            to.u8(c"m_effects_presenter->id", read(shown.id()) as u8);
            let packet = own.packet_buffer().expect("state: a writer's packet");
            let length_at = read(packet.count());
            to.u32(c"u32( 0 )", 0);
            let begins = read(packet.count());
            raw::engine_presenter_saves(shown.shows(), Some(own), Some(own));
            let length = read(packet.count()) - begins;
            packet.begin().add(length_at as usize).cast::<u32>().write_unaligned(length);
        }
    }

    /// A copy of the tree of their clips as it is now, which no world has, in place of the one that was kept there.
    ///
    /// # Safety
    /// The player is live, and the memory for the copy lives as long as what keeps it.
    unsafe fn keep_clips(&self) {
        let mut memory = raw::MutableBufferStorage::zeroed();
        let mut context = raw::CloneContextStorage::zeroed();
        let mut copy = raw::TreeSlotStorage::zeroed();
        // SAFETY: the caller's; the memory never grows, for nobody gave it anything to grow by.
        unsafe {
            memory.handle().set_begin(self.clips);
            memory.handle().capacity().write(CLIPS_SIZE);
            context.handle().set_memory(Some(memory.handle()));
            raw::engine_animation_copy(Some(self.player.this.event_channels()), Some(context.handle()), Some(copy.handle()));
            let before = self.kept.tree();
            self.kept.set_tree(copy.handle().tree());
            if let Some(before) = before {
                let left = read(before.references()).wrapping_sub(1);
                before.references().write(left);
                if left == 0 {
                    raw::engine_tree_end(Some(before));
                }
            }
        }
    }
}

/// What they own, of which their kits are made.
///
/// # Safety
/// `player` is live.
unsafe fn items(player: raw::Player) -> impl Iterator<Item = raw::ItemRecord> {
    // SAFETY: the caller's; a profile has room for as many as it says.
    let (items, count) = unsafe {
        let profile = player.profile().expect("state: a player's profile");
        (profile.items(), read(profile.item_count()))
    };
    // SAFETY: as above.
    (0..usize::from(count)).map(move |at| unsafe { items.at(at) })
}

/// The hits that slow them still.
///
/// # Safety
/// `player` is live.
unsafe fn hits(player: raw::Player) -> impl Iterator<Item = raw::RecentHit> + Clone {
    // SAFETY: the caller's; they lie between the two, if there ever were any.
    let (first, count) = unsafe {
        let hits = player.recent_hits();
        let count = hits.first().zip(hits.end()).and_then(|(first, end)| end.index_from(first));
        (hits.first(), count.unwrap_or(0))
    };
    // SAFETY: as above.
    first.into_iter().flat_map(move |first| (0..count).map(move |at| unsafe { first.at(at) }))
}

/// Where a state comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// This game kept it itself: its clips are for the objects that were there.
    History,
    /// Another game's: its clips do not know any object yet.
    World,
}

/// Whether what is in their hands is what was there before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    Same,
    Changed,
}

/// A world that is loaded, and whose part comes next.
pub struct Reading<'t> {
    pub player: Player<'t>,
    pub source: Source,
    reader: raw::BufferReader,
    /// What this game wrote for itself alone, if it has it.
    own: Option<raw::BufferReader>,
    clips: Option<raw::TreeSlot>,
    now: Time,
    context: u32,
    /// The head of their state: rows of the match's state, as the world's load restored them.
    head: Head,
}

/// What they are at.
struct Use {
    started: u32,
    offset: [f32; 3],
    point: [f32; 3],
    progress: f32,
}

impl Use {
    const NONE: Use = Use { started: 0, offset: [0.0; 3], point: [0.0; 3], progress: 0.0 };

    fn read(from: &mut Reader<'_>) -> Option<Use> {
        if from.u8()? == 0 {
            return Some(Use::NONE);
        }
        Some(Use { started: from.u32()?, offset: from.floats()?, point: from.floats()?, progress: from.f32()? })
    }
}

/// A world is checked before a player is loaded from it.
const ENDS: &str = "state: a world that ends in a player";

impl<'t> Reading<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Reading<'t> {
        use site::player_state_load as at;
        // SAFETY: at deserialize's start ECX is a live player, and what they are loaded from is on the stack.
        unsafe {
            let told = at::arguments(ctx).expect("state: deserialize's arguments");
            let player = Player::of(ctx, at::player(ctx)).expect("state: who is loaded");
            Reading {
                head: Head::of(player.this, ctx.thread()),
                player,
                source: if read(told.resolves()) != 0 { Source::World } else { Source::History },
                reader: told.reader().expect("state: a world"),
                own: told.own(),
                clips: told.clips(),
                now: Time(read(told.time())),
                context: read(told.context()),
            }
        }
    }

    /// How far into the state it has come.
    pub fn offset(&self) -> Option<u32> {
        carry_runtime::offset_of(self.reader)
    }

    /// Their pickup record (patch 85's): a row of the match's state, read and checked where the world was.
    pub fn pickup(&self) -> weapon_pickup::Record {
        self.head.pickup
    }

    /// Another patch's record: none if the state ends before.
    pub fn bytes<const N: usize>(&self) -> Option<[u8; N]> {
        carry_runtime::read_bytes(self.reader)
    }

    /// Another patch's record, as long as it says.
    pub fn take<R>(&self, read_with: impl FnOnce(&[u8]) -> Option<(R, usize)>) -> Option<R> {
        self.from(self.reader).take(read_with)
    }

    fn from(&self, reader: raw::BufferReader) -> RuleReader<'t> {
        // SAFETY: a live reader of the world that the thread loads.
        unsafe { RuleReader::from_raw(self.player.thread(), Some(reader)) }
    }

    fn next<R>(&self, parse: impl FnOnce(&mut Reader<'_>) -> Option<R>) -> R {
        self.from(self.reader).parse(parse).expect(ENDS)
    }

    /// Their time is the world's.
    pub fn begin(&self) {
        let player = self.player.this;
        // SAFETY: a live player's own.
        unsafe {
            player.time().write(self.now.0);
            // How they were hit was worked out for a time that may come again.
            let posed = player.damage_pose_time();
            posed.write(read(posed).min(self.now.0.wrapping_sub(1)));
        }
    }

    /// What they own, whether they live, and what is in their hands. Nobody hears of their body any more.
    pub fn life(&self) -> Hands {
        let (player, thread) = (self.player.this, self.player.thread());
        let head = &self.head;
        // SAFETY: a live player with all that is theirs, on the thread that ticks them.
        unsafe {
            let left = head.stored();
            assert!(
                items(player).count() == left.len(),
                "state: place {} owns {} items, and its state has the amounts of {}",
                self.player.place(),
                items(player).count(),
                left.len(),
            );
            for (item, left) in items(player).zip(left) {
                item.condition_or_stack().write(*left);
            }
            player.alive().write(head.life.alive.into());
            player.pending_death().write(head.life.has_to_die.into());
            player.need_to_select_animations().write(head.life.need_to_select_animations.into());
            player.look_pitch().write(head.aim.look_pitch);
            player.yaw().write(head.aim.rotation_y);
            player.input_rotation().write(head.input_rotation());
            player.actions().write(head.aim.actions);
            head.check_begins(player, thread);

            // the game's own readers of both streams: what this game kept for itself, and of the world the effects'
            // time and two empty lists
            let mut effects = head.effects_bytes();
            let mut world = raw::BufferReaderStorage::zeroed();
            let world = world.handle();
            world.set_begin(effects.as_mut_ptr());
            world.set_cursor(effects.as_mut_ptr());
            world.size().write(EFFECTS_BYTES as u32);
            raw::engine_effects_load(Some(player.effects()), Some(world), self.own);
            head.check_effects(player, thread);
            self.shown_effects();
            raw::engine_presenter_loads(player.own_presenter(), Some(world), self.own, Some(player.effects()));
            let taken = (world.cursor() as usize).wrapping_sub(world.begin() as usize);
            assert!(
                taken == EFFECTS_BYTES,
                "state: the readers of place {}'s effects took {taken} bytes of a world, and a head has {EFFECTS_BYTES} for them",
                self.player.place(),
            );

            let before = player.held_item();
            player.set_held_item(self.object(head.hands.held));
            head.check_held(player, thread);
            let hands = if player.held_item() == before { Hands::Same } else { Hands::Changed };
            match hands {
                Hands::Changed => {
                    if let Some(before) = before {
                        raw::engine_held_deactivate(Some(before), FOR_ANOTHER);
                    }
                    if let Some(held) = player.held_item() {
                        raw::engine_held_set_user(Some(held), Some(player));
                    }
                }
                Hands::Same => forget_listeners(player),
            }
            body::forget_everybody(player.damage_model(), thread);
            zones::forget(player);
            hands
        }
    }

    /// Who shows their effects goes on as this game kept it, if it kept it of the same; another begins them anew.
    ///
    /// # Safety
    /// The player is live.
    unsafe fn shown_effects(&self) {
        let player = self.player.this;
        // SAFETY: the caller's; the reader is live.
        unsafe {
            let Some(own) = self.own else { return player_life::show_no_effects(player) };
            let from = self.from(own);
            let id = from.parse(|from| Some(if from.u8()? != 0 { Some((from.u8()?, from.u32()?)) } else { None }));
            let Some((id, length)) = id.expect(ENDS) else { return };
            let shown = player.shown_by().expect("state: what shows a player's effects");
            if u32::from(id) == read(shown.id()) {
                raw::engine_presenter_loads(shown.shows(), Some(own), Some(own), Some(player.effects()));
            } else {
                from.parse(|from| from.take(length as usize).map(|_| ())).expect(ENDS);
                raw::engine_presenter_clear(shown.shows());
                raw::engine_presenter_clear(player.own_presenter());
                raw::engine_effect_player_represent(Some(player.effects()));
            }
        }
    }

    /// The object of the world that a head names by its number.
    ///
    /// # Safety
    /// The player is live, in a world.
    unsafe fn object(&self, id: Option<ActiveIx>) -> Option<raw::Item> {
        // SAFETY: the caller's.
        id.and_then(|id| unsafe { object_of(self.player.this, id.index() as u8) })
    }

    /// What their kit has: nothing changes its numbers but what the world says does. And what their clips are at.
    pub fn kit(&self) {
        let (player, thread) = (self.player.this, self.player.thread());
        // SAFETY: as in `life`, after which nobody whose node was in a list of theirs takes it out.
        unsafe {
            let head = &self.head;
            KitModifiers::of_player(player, thread).forget_nodes();
            player.set_pending_item(self.object(head.hands.wanted));
            head.check_wanted(player, thread);
            let (spending, movement) = (head.stamina.spending_speed, head.stamina.movement_speed);
            stamina::put(Some(player.stamina()), thread, &head.stamina(), spending, movement);
            head.check_stamina(player, thread);
            let supplies = Supplies::of(player.inventory(), thread);
            supplies.load_header(&mut head.inventory(thread), self.own, self.context);
            head.check_inventory(player, thread);
            supplies.load_items(Some(self.reader), self.own, self.context);
            raw::engine_animation_restore(Some(player.event_channels()), self.clips, self.now.0);
        }
    }

    /// How they stand and go, and what is wrong with them.
    pub fn body(&self, hands: Hands) {
        let (player, thread) = (self.player.this, self.player.thread());
        // SAFETY: as in `life`.
        unsafe {
            if let Some(held) = player.held_item() {
                raw::engine_held_activate(Some(held), (hands == Hands::Changed).into());
            }
            let (jump, speed) = self.next(|from| Some((from.u8()?, from.f32()?)));
            player.jump().write(jump.into());
            player.speed().write(speed);
            body::take(player.damage_model(), thread, Some(self.reader), self.own);

            // What they were at has them again as it is loaded itself.
            let (user, at) = (player.use_user(), self.next(Use::read));
            user.set_used(None);
            user.started().write(at.started);
            write_floats(user.offset(), at.offset);
            write_floats(user.point(), at.point);
            user.progress().write(at.progress);

            player.spawned().write(self.next(|from| from.u32()));
            if self.source == Source::World {
                raw::engine_animation_resolve(Some(player.clips()), Some(player.event_channels()));
            }
            let mut stands = [0.0; 16];
            raw::engine_tree_place(player.animation_tree(), stands.as_mut_ptr(), player.address() as *const _);
            write_floats(player.transform(), stands);
            // the eye is of the state alone: a load of the same state before left it beside the state
            player_kept::head(player, thread, self.now);
            player_life::forget_the_move(player);
            if self.player.alive() {
                let controller = player_life::controller(player);
                walker::take(controller, thread, Some(self.reader));
                walker::put_at(controller, &to_physics(&stands));
            }

            let (spotted, spots_for, stagger, hits) =
                self.next(|from| Some((from.u32()?, from.u32()?, from.f32()?, from.u32()?)));
            player.spotted_time().write(spotted);
            player.spots_for().write(spots_for);
            self.player.stagger_anew(stagger);
            player.recent_hits().set_end(player.recent_hits().first());
            for _ in 0..hits {
                let (time, stopping) = self.next(|from| Some((from.u32()?, from.f32()?)));
                let mut hit = raw::RecentHitStorage::zeroed();
                hit.handle().time().write(time);
                hit.handle().stopping().write(stopping);
                raw::engine_remember_hit(Some(player.recent_hits()), Some(hit.handle()));
            }
            let disabled = u8::from(self.next(|from| from.u8()) != 0);
            if read(player.respawn_disabled()) != disabled {
                raw::engine_player_respawn_disabled(Some(player), disabled.into());
            }
        }
    }

    /// Whoever lives is in the physics world, and nobody else.
    pub fn bodies(&self) {
        // SAFETY: a live player, on the thread that changes the physics world.
        unsafe {
            if self.player.alive() {
                player_life::enter(self.player.this);
            } else {
                player_life::leave(self.player.this);
            }
        }
    }
}

/// Nobody is told any more what comes in their clips: whoever wants to be says so again.
///
/// # Safety
/// `player` is live, on the thread that ticks them.
unsafe fn forget_listeners(player: raw::Player) {
    // SAFETY: the caller's.
    unsafe {
        let animation = player.event_channels();
        raw::engine_listeners_end(read(animation.channels()));
        animation.channels().write(0);
        animation.set_first_free(animation.room());
        animation.left().write(LISTENERS_SIZE);
    }
}
