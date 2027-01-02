//! The world of a match saved and loaded, for patch 523 (world_state): each thing of it in the game's order, into its own part
//! of a kept state and out of it. On the match's own thread.

use engine_math::GameTime;
use game_core::step::Places;
use match_state::error::DecodeError;
use srp_validate::world;

use super::artefact_hunt::RuleReader;
use super::context::Context;
use super::desync::{Load, LoadKind};
use super::hook::Thread;
use super::presence;
use super::saving::Saving;
use super::ticks::{self, TickList};
use super::world::read;
use super::world_step::MatchWorld;
use super::{bullet_manager, match_host, match_setup, match_statistics, player_kept, player_rows, world_context};
use crate::raw::{self, site};

/// What a world was at a time.
pub struct State(pub(super) raw::HistoryItem);

/// A match is made (`match_core.made`): the state of it that is Rust's begins, empty, with the game's settings as they are.
pub fn match_made(ctx: &Context<'_>) {
    match_host::begin(ctx.thread());
    match_setup::made(ctx.thread());
}

/// The match is ready (`match_core.insert`): what is fixed at its start is read into its setup.
pub fn match_ready(ctx: &Context<'_>) {
    // SAFETY: at the project step's entry [esp+4] is the live match, made ready.
    unsafe {
        let pvp = site::match_core_insert::frame(ctx).and_then(|frame| frame.pvp_match());
        match_setup::at_start(pvp.expect("state: the match that is ready").core(), ctx.thread());
    }
}

/// The game's world has unloaded its match (`match_core.unloaded`): nothing of its state is kept.
pub fn match_unloaded(ctx: &Context<'_>) {
    match_host::end(ctx.thread());
}

/// Whether the match's state that is Rust's can be read of a world of another game, which the format's check passed with
/// `context`: what the world's check asks before the world is loaded (`world_check`, patch 87).
pub fn reads(thread: &Thread, frame: &world::Frame<'_>, context: &world::Context<'_>) -> Result<(), DecodeError> {
    match_host::with(thread, |host| host.reads(frame, context))
}

/// The game reads a world of another game (`world_load.read`): the parts of it that are Rust's are read from its bytes
/// now, with the context the world's check reads it with, and wait for the load of the state the game reads it into.
pub fn world_read(ctx: &Context<'_>) {
    let thread = ctx.thread();
    // SAFETY: at deserialize's start the live core and the reader at the world are on the stack; the reader's bytes, from
    // its cursor to its end, outlive the call.
    unsafe {
        let told = site::world_load_read::arguments(ctx).expect("state: the arguments of a world's read");
        let (core, reader) = (told.core().expect("state: a world"), told.reader().expect("state: a world's reader"));
        let (begin, at, size) = (reader.begin() as usize, reader.cursor() as usize, read(reader.size()) as usize);
        let state = core::slice::from_raw_parts(reader.cursor().cast_const(), (begin + size).saturating_sub(at));
        let game = world_context::from_core(core, crate::freeze_tag::active(thread), crate::free_for_all::ladder(thread).is_some());
        crate::world_check::read_with(thread, game, state, |read| {
            let (frame, context) = read.expect("state: a world of another game that its match cannot frame");
            match_host::with(thread, |host| host.receive(frame, context));
        });
    }
}

pub fn saved<'t>(ctx: &'t Context<'_>) -> (MatchWorld<'t>, State) {
    use site::world_state_save as at;
    // SAFETY: at serialize's start the live core and a state are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("state: serialize's arguments");
        let world = MatchWorld { core: told.core().expect("state: a world"), thread: ctx.thread() };
        (world, State(told.state().expect("state: where it is kept")))
    }
}

impl MatchWorld<'_> {
    /// The players who are in it. The head of each one's state (from the kit they have and the one they chose on) is
    /// rows of the match's state, gathered where the player is saved and kept with the state; the state's own bytes are
    /// their items and the rest. With `SKHID_CHECK_ROWS` the kits are written as a world has them, for who holds the
    /// rows against the head's own writers (`player_rows::save_head`).
    pub fn save_players(&self, State(state): &State) {
        // SAFETY: as `now`; a state has room for each place of a match.
        unsafe {
            raw::engine_state_emptied(Some(*state));
            state.time().write(self.now().0);
            let places = self.places();
            player_rows::begin(self.thread, |place| places.has(place));
            for place in places.iter() {
                let (entry, to) = (self.place(place), state.players().at(place));
                let writer = to.world().writer();
                writer.place().write(place as u8);
                let kit = read(entry.kit());
                if player_kept::rows_checked(self.thread) {
                    let out = Saving::of(Some(writer), c"world_state::save_players", self.thread);
                    out.u8(c"current_index", kit);
                    out.u8(c"target_index", read(entry.next_kit()));
                }
                let player = entry.kits().at(kit.into()).player();
                raw::engine_player_save(player, Some(writer), Some(to.own().writer()), to.clips(), Some(to.kept()));
            }
            player_rows::kept(self.thread, match_host::StateId::of(*state), self.now());
        }
    }

    /// The bullets are Rust's (`match_host::OURS`): no walk and no bytes of theirs, a copy that is kept with the state. What
    /// our patches keep with the bullets is written into the state behind it, by `save`.
    pub fn save_bullets(&self, State(state): &State, save: impl FnOnce(&bullet_manager::Bullets<'_>, &bullet_manager::Keeping)) {
        // SAFETY: as `now`; the state is the one this save writes.
        unsafe {
            let bullets = bullet_manager::Bullets::of(self.core.bullets().expect("state: a world's bullets"), self.thread);
            save(&bullets, &bullet_manager::Keeping::of(*state, self.now()));
        }
    }

    /// The match's own: what each place did, its rules, and who may come back.
    pub fn save_match(&self, State(state): &State) {
        // SAFETY: as `now`; a match has statistics from its start to its end.
        unsafe {
            if let Some(statistics) = self.core.statistics() {
                match_statistics::save(statistics, state.statistics().writer(), self.thread);
            }
            let writer = Some(state.rules().writer());
            for rule in self.rules() {
                raw::engine_rule_save(Some(rule), writer);
            }
            let out = Saving::of(writer, c"world_state::save_match", self.thread);
            let board = self.core.blackboard();
            out.bool(c"team_1_respawn", read(board.team_1_respawn()) != 0);
            out.bool(c"team_2_respawn", read(board.team_2_respawn()) != 0);
        }
    }

    /// The things of the map, and the effects that are no player's.
    pub fn save_things(&self, State(state): &State) {
        // SAFETY: as `now`; the list leads to live things.
        unsafe {
            for thing in core::iter::successors(self.core.saved().head(), |thing| thing.next()) {
                raw::engine_thing_save(Some(thing), Some(state.things().writer()), Some(state.things_own().writer()));
            }
            let writer = Some(state.effects().writer());
            raw::engine_emitter_save(self.core.start_effect(), writer, None);
            raw::engine_effects_save(Some(self.core.effects()), writer, None);
            raw::engine_presenter_saves(self.holder().shows(), writer, None);
        }
    }

    /// Whether the match is over, by any of its rules.
    pub fn save_end(&self, State(state): &State) {
        // SAFETY: as `now`.
        unsafe {
            let is_over = self.rules().any(|rule| raw::engine_rule_is_over(Some(rule), self.now().0) != 0);
            state.is_over().write(is_over.into());
        }
    }

    /// Who shows the effects that are no player's.
    fn holder(&self) -> raw::EffectPresenterHolder {
        // SAFETY: as `now`.
        unsafe { self.core.presenters().expect("state: who shows the world's effects").holder() }
    }
}

/// The reader of a part of a state.
///
/// # Safety
/// The state is live, and keeps its bytes while they are read.
unsafe fn reader_of(part: raw::StatePart) -> raw::BufferReaderStorage {
    let mut reader = raw::BufferReaderStorage::zeroed();
    // SAFETY: the caller's.
    unsafe {
        let (packet, to) = (part.packet(), reader.handle());
        to.set_begin(packet.begin());
        to.set_cursor(packet.begin());
        to.size().write(read(packet.count()));
    }
    reader
}

fn has_more(reader: raw::BufferReader) -> bool {
    // SAFETY: a reader of `reader_of`.
    unsafe { reader.cursor() != reader.begin().add(read(reader.size()) as usize) }
}

/// A state that a world becomes.
pub struct Loading<'t> {
    pub world: MatchWorld<'t>,
    state: raw::HistoryItem,
    kind: LoadKind,
    /// A word the caller has for what is loaded.
    context: u32,
}

impl<'t> Loading<'t> {
    pub fn of(ctx: &'t Context<'_>) -> Loading<'t> {
        use site::world_state_load as at;
        // SAFETY: at deserialize's start the live core, a state and a word are on the stack.
        unsafe {
            let told = at::frame(ctx).expect("state: deserialize's arguments");
            Loading {
                world: MatchWorld { core: told.core().expect("state: a world"), thread: ctx.thread() },
                state: told.item().expect("state: what it becomes"),
                kind: LoadKind::parse(read(told.return_address())),
                context: read(told.context()),
            }
        }
    }

    pub fn thread(&self) -> &'t Thread {
        self.world.thread
    }

    fn time(&self) -> GameTime {
        // SAFETY: `of`'s contract.
        GameTime(unsafe { read(self.state.time()) })
    }

    pub fn what(&self) -> Load {
        Load { kind: self.kind, time: self.time().0 }
    }

    /// The players, in the game or out of it as they were at the state's time.
    pub fn players(&self) -> Came {
        let world = &self.world;
        // SAFETY: `of`'s contract; both know the places of the match alone.
        unsafe {
            // what a load of this state made before is kept with it (`match_host::Derived`)
            let state = match_host::Loaded::of(self.state);
            match_host::with(world.thread, |host| host.loads(Some(state)));
            // the players' heads are rows of the match's state: the state's, before the first of them is asked
            player_rows::restored(world.thread, state, self.time());
            // what happens in the world while it is loaded is no news
            world.core.is_loading().write(1);
            let then = presence::at(world.core, self.time());
            let came = then.but(world.places());
            for place in world.places().but(then).iter() {
                raw::engine_player_take_out(self.player(place), 1);
                world.set_places(world.places().without(place));
                ticks::leave(world.core, world.place(place).node());
            }
            for place in came.iter() {
                world.set_places(world.places().with(place));
                ticks::join(world.core, world.place(place).node(), TickList::Players);
            }
            world.core.time().write(self.time().0);
            for place in world.places().iter() {
                self.load_player(place, came.has(place));
            }
            Came(came)
        }
    }

    /// The player of the kit a place has now.
    ///
    /// # Safety
    /// The match has the place.
    unsafe fn player(&self, place: usize) -> Option<raw::Player> {
        // SAFETY: the caller's.
        unsafe {
            let entry = self.world.place(place);
            entry.kits().at(read(entry.kit()).into()).player()
        }
    }

    /// The player of the kit a place had then takes the place of the one it has now, who goes out of the world first; not that
    /// of a place that just came, who is not in it.
    ///
    /// # Safety
    /// As `player`.
    unsafe fn load_player(&self, place: usize, just_came: bool) {
        // SAFETY: the caller's; the readers and the state outlive the call.
        unsafe {
            let (entry, from) = (self.world.place(place), self.state.players().at(place));
            let (mut world, mut own) = (reader_of(from.world()), reader_of(from.own()));
            let (world, own) = (world.handle(), own.handle());
            // their state begins with their kits, which are of its head: rows of the match's state; what the state itself
            // has of them is the items and the rest, and a place it has nothing of was not in the world it is of
            assert!(has_more(world), "state: a place's state");
            let [kit, next_kit] = player_rows::kits(self.world.thread, place);
            entry.next_kit().write(next_kit);
            let is_another = read(entry.kit()) != kit;
            entry.is_another_kit().write(is_another.into());
            if !just_came {
                raw::engine_player_take_out(self.player(place), is_another.into());
            }
            entry.kit().write(kit);
            let own = Some(own).filter(|&own| has_more(own));
            let (time, resolves) = (self.time().0, read(self.state.resolves()).into());
            raw::engine_player_load(
                self.player(place), Some(world), own, Some(from.kept()), time, resolves, self.context, is_another.into(),
            );
        }
    }

    /// The bullets are Rust's: copied back from what was kept with the state, which for a world of another game is what
    /// `world_read` read of its bytes. The reader is of the state's bullets' bytes, where our patches keep theirs.
    pub fn bullets(&self, load: impl FnOnce(bullet_manager::Bullets<'t>, bullet_manager::SavedBullets<'t>)) {
        // SAFETY: `of`'s contract; the reader outlives the call.
        unsafe {
            let mut reader = reader_of(self.state.bullets());
            let manager = self.world.core.bullets().expect("state: a world's bullets");
            let bullets = bullet_manager::Bullets::of(manager, self.world.thread);
            load(bullets, bullet_manager::SavedBullets::of(self.state, reader.handle(), self.world.thread));
        }
    }

    pub fn the_match(&self) {
        let core = self.world.core;
        // SAFETY: `of`'s contract; the readers outlive the calls.
        unsafe {
            let mut reader = reader_of(self.state.rules());
            if let Some(statistics) = core.statistics() {
                match_statistics::load(statistics, reader_of(self.state.statistics()).handle(), self.world.thread);
            }
            for rule in self.world.rules() {
                raw::engine_rule_load(Some(rule), Some(reader.handle()), self.context);
            }
            let may_come_back = RuleReader::from_raw(self.world.thread, Some(reader.handle()))
                .parse(|from| Some([from.u8()? != 0, from.u8()? != 0]))
                .expect("state: who may come back");
            for (team, may) in (0..).zip(may_come_back) {
                raw::engine_blackboard_set_bool(team, Some(core.blackboard()), (&raw const may).cast());
            }
        }
    }

    pub fn things(&self) {
        let core = self.world.core;
        // SAFETY: `of`'s contract; the readers outlive the calls, and a list's links lead to live things.
        unsafe {
            let (mut things, mut own) = (reader_of(self.state.things()), reader_of(self.state.things_own()));
            let mut effects = reader_of(self.state.effects());
            for thing in core::iter::successors(core.saved().head(), |thing| thing.next()) {
                let own = Some(own.handle()).filter(|&own| has_more(own));
                raw::engine_thing_load(Some(thing), Some(things.handle()), own, self.context);
            }
            let from = Some(effects.handle());
            raw::engine_emitter_load(core.start_effect(), from, None);
            raw::engine_effects_load(Some(core.effects()), from, None);
            let holder = self.world.holder();
            raw::engine_presenter_loads(holder.shows(), from, None, Some(core.effects()));
            if core.effects().presenter() != Some(holder) {
                core.effects().set_presenter(Some(holder));
                raw::engine_effect_player_represent(Some(core.effects()));
            }
            for thing in core::iter::successors(core.saved().head(), |thing| thing.next()) {
                raw::engine_thing_loaded(Some(thing), Some(core));
            }
        }
    }

    /// The players are in the world again, each with their body.
    pub fn bodies(&self, Came(came): Came) {
        let world = &self.world;
        // SAFETY: `of`'s contract.
        unsafe {
            for place in world.places().iter() {
                let is_new = came.has(place) || read(world.place(place).is_another_kit()) != 0;
                raw::engine_player_insert(self.player(place), is_new.into());
            }
        }
    }

    /// The world is as the state was: what happens in it from now on is news.
    pub fn end(self) {
        match_host::with(self.world.thread, |host| host.loads(None));
        // SAFETY: `of`'s contract.
        unsafe { self.world.core.is_loading().write(0) };
    }
}

/// The places that came into the world by a load.
pub struct Came(Places);
