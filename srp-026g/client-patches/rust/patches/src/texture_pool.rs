//! Patch 182: the streamed textures' slots belong to what is on screen ([`Phase`]), and a
//! streamed texture that wants a size whose pool slots are all taken gets a new slot of that
//! size while the phase's budget, the pool and the device can take one (`NoSlot::grow`);
//! otherwise it takes the nearest size that has a free slot (client_patch.md 3.99).
//!
//! The pools are a fixed table of slots per size (60 of 2048x2048 BC1, 30 of BC3, 120 of
//! 1024x1024, ...; `vostok::texture_pool`), whatever the video memory. Stock, a request for a
//! size whose slots are all taken is cancelled, so the texture keeps the mips it has, however
//! few (often the small ones it was loaded with), until a slot of exactly that size frees: a
//! surface stays blurred while other textures hold every slot of its size. A request now makes
//! its slot as a load with no slot left does (texture_pool::take), and asks again at the next
//! batch when it took another size. After a camera cut, a large upgrade can trade dispatch
//! order with an earlier reduction (see `on_dispatch`).
//!
//! The lobby's scene stays loaded through a match, and stock it kept its textures at the sizes
//! its last view asked: in the Room at 2560x1440 every 2048x2048 BC3 slot and 45 of the 60 BC1
//! ones, 457 MiB of slots, none of it drawn. So the slots have one owner, [`SLOTS`], and it
//! turns with what the player sees ([`step`]): under a match's loading screen the lobby's
//! textures are asked at their smallest and the slots made for the lobby go; the match's scene
//! then has the table and its own budget; back in the lobby its textures are asked at its
//! view's sizes again.
//!
//! A texture that ends below the size it asks is said in the game's log, a warning, once while
//! what it asks and gets stays the same ([`report`]), and the first time a match's streaming
//! has nothing left to load a line says how many are ([`summary`]). With
//! `SKHID_TEXTURE_STREAMING_LOG=on` (read once) the patches' log has every request without a
//! slot, the made ones too.

#![forbid(unsafe_code)]

use crate::vostok::console;
use crate::vostok::log::{Piece, Piece::*, parts};
use crate::vostok::streaming::SceneKey;
use crate::vostok::texture_pool::{Batch, Dispatch, Level, NoSlot, Pool, PoolRef, Requests, Want};

use crate::vostok::{Context, Flow, GameCell, Lock, NoExit, TexturePoolOnNoSlotExit, TexturePoolOnTakeNoneExit, Thread};

/// The sizes a request may take instead of `wanted`, nearest it first: for more mips those
/// below it and above `resident`, for fewer those above it and below `resident`.
fn between(resident: Level, wanted: Level) -> impl Iterator<Item = Level> {
    let more = wanted.mips > resident.mips;
    let (large, small) = if more { (wanted, resident) } else { (resident, wanted) };
    let gap = large.mips.saturating_sub(small.mips);
    (1..gap).filter_map(move |step| large.smaller(if more { step } else { gap - step }))
}

/// Whose the slots are: what the player sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The lobby is shown: its textures at the sizes its view asks. A slot made now is the
    /// lobby's own (its count here), let go when a match loads.
    Lobby(LobbyMade),
    /// A match's loading screen is up over the lobby, which is still drawn under it: its
    /// textures are asked at their smallest, no slot is made, and each batch lets go the
    /// lobby's own slots that are free.
    Leaving(LobbyMade),
    /// The slots are the match's, whose scene this is, and its streaming has run no batch yet.
    /// None before the game loaded a world: the login menu hid the lobby.
    Entering(Option<SceneKey>),
    /// The match's textures load, its batches tell when they have: a slot made is the match's,
    /// and stays.
    Filling(SceneKey),
    /// The match's streaming had nothing left to load once: the map has loaded.
    Match,
}

/// What the player's way through the game tells the slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A match's loading screen is shown (`level_loading.ui`).
    Loading,
    /// What is streamed is the match's scene, no longer the lobby's: under the loading screen once
    /// the match is built (patch 499), and when the lobby is hidden (`lobby_menu.deactivate`).
    Hidden(Option<SceneKey>),
    /// The lobby is the scene drawn again (`lobby_menu.activated`).
    Shown,
    /// The match was closed (`match_recovery.close`): before it was entered, the lobby stays.
    Closed,
    /// A streaming batch of this scene gave slots to requests.
    Loads(SceneKey),
    /// A streaming batch of this scene had no request to give a slot.
    Idle(SceneKey),
}

/// What a turn leaves to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Nothing,
    /// The lobby's own slots that it still held when it was hidden are the match's now: their
    /// bytes go to the match's count.
    HandOver(u64),
    /// The map has loaded: the summary line.
    Summary,
}

/// The slots' one transition: total over the events, an event that tells a phase nothing
/// leaves it.
fn step(phase: Phase, event: Event) -> (Phase, Action) {
    use Event as E;
    use Phase as P;
    match (phase, event) {
        (P::Lobby(made), E::Loading) => (P::Leaving(made), Action::Nothing),
        // a world entered without a loading screen (a replay) hides the lobby as it is
        (P::Lobby(made) | P::Leaving(made), E::Hidden(map)) => (P::Entering(map), Action::HandOver(made.bytes())),
        (P::Leaving(made), E::Closed | E::Shown) => (P::Lobby(made), Action::Nothing),
        // the login menu had hidden the lobby under the load
        (P::Entering(_), E::Hidden(map)) => (P::Entering(map), Action::Nothing),
        // a scene's first batch has no answer of the worker's to ask by: only a later one with
        // nothing to load tells the map has loaded. (The lobby's last can come after it was hidden.)
        (P::Entering(Some(map)), E::Loads(scene) | E::Idle(scene)) if map == scene => (P::Filling(map), Action::Nothing),
        (P::Filling(map), E::Idle(scene)) if map == scene => (P::Match, Action::Summary),
        (P::Entering(_) | P::Filling(_) | P::Match, E::Shown) => (P::Lobby(LobbyMade::NONE), Action::Nothing),
        (phase, _) => (phase, Action::Nothing),
    }
}

/// What the scene being streamed is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The sizes its view needs.
    View,
    /// Every texture's smallest size: the scene is drawn but not seen.
    Smallest,
}

/// The slots' owner: the phase, and the bytes of the slots made that stay (the match's).
struct Slots {
    phase: Phase,
    made: u64,
}

static SLOTS: Lock<Slots> = Lock::new(Slots { phase: Phase::Lobby(LobbyMade::NONE), made: 0 });

/// The video memory the slots made for a match may take in all, for the game's life (they
/// stay in their pools for any texture of their size, as the table's do), and only while the
/// table is at full size: a card that holds it and 60 MB more (vostok::texture_pool). The
/// camouflage a game bakes holds big slots of the table at full size, outside the streaming
/// (none when patch 70 had the bakes on disk): on a live Cologne match with an empty bake
/// folder, 39 of 2048x2048 BC1, 43 of 1024x1024, 10 of 2048x2048 BC3, about 200 MB. As much
/// as patch 70 keeps of them (KEPT_BYTES).
const MATCH_BUDGET: u64 = 256 << 20;

/// The slots the lobby may add for the looks it keeps (its own, not [`MATCH_BUDGET`]'s): they
/// go when a match loads, slots and video memory both.
const LOBBY_BUDGET: u64 = 192 << 20;

/// Whose count a new slot goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Lobby,
    Match,
}

/// Why a request that wants more mips got no new slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotMade {
    /// The table has no pool of its format to grow (BC1 and BC3 only).
    Format,
    /// The lobby is giving its slots back under a loading screen.
    Leaving,
    /// The budget is used.
    Budget,
    /// The pool's room is full, the table was halved for the video memory, or the device made
    /// no texture of that size.
    Refused,
}

impl Slots {
    /// Whose count a new slot of `bytes` would go to now.
    fn source(&self, bytes: u64) -> Result<Source, NotMade> {
        match self.phase {
            Phase::Lobby(made) if made.bytes() + bytes <= LOBBY_BUDGET => Ok(Source::Lobby),
            Phase::Leaving(_) => Err(NotMade::Leaving),
            Phase::Lobby(_) | Phase::Entering(_) | Phase::Filling(_) | Phase::Match => {
                if self.made + bytes <= MATCH_BUDGET { Ok(Source::Match) } else { Err(NotMade::Budget) }
            }
        }
    }

    /// A slot of `bytes` was made in `pool` for `source`. The lobby's is counted with its pool
    /// while the lobby is still shown and has a place for the pool; any other stays.
    fn count(&mut self, pool: Option<PoolRef>, bytes: u64, source: Source) {
        let counted = match (&mut self.phase, source, pool) {
            (Phase::Lobby(made), Source::Lobby, Some(pool)) => made.count(pool, bytes),
            _ => false,
        };
        if !counted {
            self.made += bytes;
        }
    }

    fn turn(&mut self, event: Event) -> (Phase, Action) {
        let (next, action) = step(self.phase, event);
        self.phase = next;
        if let Action::HandOver(bytes) = action {
            self.made += bytes;
        }
        (next, action)
    }
}

/// The lobby's own slots of each pool: the pool, how many, the bytes of one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LobbyMade([Option<(PoolRef, u32, u64)>; 32]);

impl LobbyMade {
    const NONE: LobbyMade = LobbyMade([None; 32]);

    fn bytes(&self) -> u64 {
        self.0.iter().flatten().map(|&(_, count, bytes)| u64::from(count) * bytes).sum()
    }

    /// One more slot of `pool`; false when 32 other pools have slots already.
    fn count(&mut self, pool: PoolRef, bytes: u64) -> bool {
        if let Some(entry) = self.0.iter_mut().flatten().find(|entry| entry.0 == pool) {
            entry.1 += 1;
        } else if let Some(room) = self.0.iter_mut().find(|room| room.is_none()) {
            *room = Some((pool, 1, bytes));
        } else {
            return false;
        }
        true
    }

    /// Each counted slot whose pool's last slot is free goes (slots of one pool are alike:
    /// whichever is last and free is the one let go).
    fn let_go(&mut self, batch: &Batch) {
        for room in self.0.iter_mut() {
            let Some((pool, count, _)) = room.as_mut() else { continue };
            while *count > 0 && batch.pop_free(*pool) {
                *count -= 1;
            }
            if *count == 0 {
                *room = None;
            }
        }
    }
}

/// The player's way through the game, told by the hooks that see it (the lobby's are
/// lobby_dress's): the slots turn, and a turn that changes the phase is a line of the
/// patches' log.
pub fn turn(thread: &Thread, event: Event) {
    let (before, after, action, made) = SLOTS.with(thread, |slots| {
        let before = slots.phase;
        let (after, action) = slots.turn(event);
        (before, after, action, slots.made)
    });
    if core::mem::discriminant(&before) == core::mem::discriminant(&after) {
        return;
    }
    // another scene's textures: what was said of the last one's is forgotten
    LAST.with(thread, |last| last.fill(None));
    let mib = |bytes: u64| Dec((bytes >> 20) as u32);
    let what: &[Piece] = match after {
        Phase::Lobby(_) => &[Text("the lobby is shown: its textures at its view's sizes")],
        Phase::Leaving(_) => &[Text("a match loads: the lobby's textures asked at their smallest, its own slots let go")],
        Phase::Entering(_) => &[Text("the lobby is left: the slots are the match's")],
        Phase::Filling(_) => &[Text("the match's textures load")],
        Phase::Match => &[Text("the map has loaded")],
    };
    let kept;
    let handed: &[Piece] = match action {
        Action::HandOver(bytes) if bytes > 0 => {
            kept = [Text("; "), mib(bytes), Text(" MiB of the lobby's own slots were still held and stay")];
            &kept
        }
        _ => &[],
    };
    let total = [Text("; slots made that stay "), mib(made), Text(" of "), mib(MATCH_BUDGET), Text(" MiB")];
    parts(&[&[Text("texture_pool: ")], what, handed, &total]);
    if action == Action::Summary {
        summary(thread, made);
    }
}

/// What the scene being streamed is asked for now (process_streaming's launch, patch 137's
/// hook, gives the worker a far eye for the smallest).
pub fn asked(thread: &Thread) -> Asked {
    match SLOTS.with(thread, |slots| slots.phase) {
        Phase::Leaving(_) => Asked::Smallest,
        Phase::Lobby(_) | Phase::Entering(_) | Phase::Filling(_) | Phase::Match => Asked::View,
    }
}

/// Whether the match's streaming had nothing left to load once ([`Phase::Match`]).
pub fn map_loaded(thread: &Thread) -> bool {
    SLOTS.with(thread, |slots| matches!(slots.phase, Phase::Match))
}

/// `level_loading.ui`: lobby_menu::switch_to_level_loading shows a match's loading screen over
/// the lobby.
pub fn on_loading(ctx: &mut Context<'_>) -> Flow<NoExit> {
    turn(ctx.thread(), Event::Loading);
    Flow::Continue
}

/// The bytes of the slots made that stay, and of the lobby's own alive (the lobby's timing
/// says them).
pub(crate) fn made(thread: &Thread) -> (u64, u64) {
    SLOTS.with(thread, |slots| {
        let lobby = match slots.phase {
            Phase::Lobby(made) | Phase::Leaving(made) => made.bytes(),
            Phase::Entering(_) | Phase::Filling(_) | Phase::Match => 0,
        };
        (slots.made, lobby)
    })
}

/// Whether the lobby may still add slots for a look: while it is shown, a look's worth of its
/// budget left (a parked look takes up to 7 MiB of slots, lobby-dress.md).
pub fn lobby_room(thread: &Thread) -> bool {
    SLOTS.with(thread, |slots| matches!(slots.phase, Phase::Lobby(made) if made.bytes() + (8 << 20) <= LOBBY_BUDGET))
}

/// process_streaming at a request whose size has no free slot (`streaming.no_slot`).
pub fn on_no_slot(ctx: &mut Context<'_>) -> Flow<TexturePoolOnNoSlotExit> {
    let Some(mut request) = NoSlot::at_site(ctx) else {
        return Flow::Continue;
    };
    let thread = ctx.thread();
    let want = request.want();
    let more = want.wanted.mips > want.resident.mips;
    // a slot is made for more mips only: a request for fewer takes a size that has one
    let source = match slot_bytes(want.wanted, want.format) {
        _ if !more => None,
        None => Some(Err(NotMade::Format)),
        Some(bytes) => Some(SLOTS.with(thread, |slots| slots.source(bytes)).map(|source| (bytes, source))),
    };
    let (outcome, why) = match source {
        Some(Ok((bytes, source))) if request.grow(want.wanted) => {
            let pool = request.pool_ref(want.wanted);
            SLOTS.with(thread, |slots| slots.count(pool, bytes, source));
            (Outcome::Made, None)
        }
        _ => {
            let why = source.map(|made| made.err().unwrap_or(NotMade::Refused));
            match between(want.resident, want.wanted).find(|&level| request.take(level)) {
                Some(level) => (Outcome::Took(level), why),
                None => (Outcome::Stays, why),
            }
        }
    };
    report(thread, &request, want, outcome, why);
    match outcome {
        Outcome::Made | Outcome::Took(_) => Flow::Exit(TexturePoolOnNoSlotExit::Next),
        Outcome::Stays => Flow::Continue,
    }
}

/// texture_pool::take with no slot of the kind asked (`texture_pool.take_none`): a free slot of
/// the pool before a new one. A load's promise is gone when another scene's batch came before
/// it (each batch clears every pool's): the lobby's, hidden with loads on their way.
pub fn on_take_none(ctx: &mut Context<'_>) -> Flow<TexturePoolOnTakeNoneExit> {
    if crate::vostok::texture_pool::take_any_free(ctx) {
        Flow::Exit(TexturePoolOnTakeNoneExit::Taken)
    } else {
        Flow::Continue
    }
}

/// process_streaming before a batch is given slots (`streaming.batch`): a new batch's tally,
/// and under a loading screen each of the lobby's own slots that is the last of its pool and
/// free goes.
pub fn on_batch(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    BELOW.with(thread, |below| *below = Below::default());
    let Some(batch) = Batch::at_site(ctx) else { return Flow::Continue };
    SLOTS.with(thread, |slots| {
        if let Phase::Leaving(made) = &mut slots.phase {
            made.let_go(&batch);
        }
    });
    Flow::Continue
}

/// What a request with no slot of its size got.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// A new slot of the size it wants.
    Made,
    /// A free slot of another size, the nearest to the one it wants.
    Took(Level),
    /// Nothing: it keeps the mips it has (stock).
    Stays,
}

/// A slot's video memory: the BC1 (46h) or BC3 (4Ch) blocks of each of its mips; none for
/// another format (the table has none).
pub(crate) fn slot_bytes(level: Level, format: u32) -> Option<u64> {
    let block = match format {
        0x46 => 8,
        0x4C => 16,
        _ => return None,
    };
    let blocks = |side: u32| u64::from(side.max(1).div_ceil(4));
    let mip_bytes = |mip: u32| blocks(level.width >> mip) * blocks(level.height >> mip) * block;
    Some((0..level.mips.min(32)).map(mip_bytes).sum())
}

/// The textures of a batch that end below the size they ask: by one size, by two, by more.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Below([u32; 3]);

impl Below {
    fn note(&mut self, sizes: u32) {
        self.0[(sizes.clamp(1, 3) - 1) as usize] += 1;
    }
}

/// This batch's, the render thread's.
static BELOW: Lock<Below> = Lock::new(Below([0; 3]));

/// The textures said, by their index in the scene, with the mips they wanted and had then.
const LOGGED: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Logged {
    wanted: u8,
    got: u8,
}

static LAST: Lock<[Option<Logged>; LOGGED]> = Lock::new([None; LOGGED]);

/// A line's pieces as text for the game's log.
fn game_text(parts: &[&[Piece]]) -> console::Line {
    let mut line = console::Line::new();
    for piece in parts.iter().flat_map(|part| part.iter()) {
        match *piece {
            Text(text) => line.push(text),
            Dec(value) => line.number(value),
            Hex(value) => line.number(value),
        }
    }
    line
}

/// A request with no slot of its size, said: a texture left below the size it asks is a
/// warning of the game's log (the console shows it) and a line of the patches' log, once while
/// what it asks and gets stays the same; with the switch every request is in the patches' log.
/// Under a loading screen the lobby's textures are meant to be small: nothing is said.
fn report(thread: &Thread, request: &NoSlot, want: Want, outcome: Outcome, why: Option<NotMade>) {
    let got = match outcome {
        Outcome::Made => want.wanted,
        Outcome::Took(level) => level,
        Outcome::Stays => want.resident,
    };
    let below = want.wanted.mips.saturating_sub(got.mips);
    let warn = below > 0 && why != Some(NotMade::Leaving);
    if warn {
        BELOW.with(thread, |tally| tally.note(below));
    }
    if !warn && !log_on(thread) {
        return;
    }
    let now = Logged { wanted: want.wanted.mips as u8, got: got.mips as u8 };
    let fresh = match LAST.with(thread, |last| last.get_mut(want.texture as usize).map(|at| at.replace(now))) {
        Some(before) => before != Some(now),
        None => true,
    };
    if !fresh {
        return;
    }
    let path = core::str::from_utf8(request.path()).unwrap_or("(a path not text)");
    let format = match want.format {
        0x46 => Text("BC1"),
        0x4C => Text("BC3"),
        other => Dec(other),
    };
    let slots;
    let pool: &[Piece] = match request.pool(want.wanted) {
        Pool::Absent => &[Text("no pool of that size")],
        Pool::Slots { total, reserved, occupied } => {
            slots = [
                Text("all "),
                Dec(total),
                Text(" slots taken ("),
                Dec(occupied.in_scene),
                Text(" this scene's, "),
                Dec(occupied.other_elsewhere),
                Text(" a hidden scene's, "),
                Dec(occupied.baked_elsewhere),
                Text(" baked, "),
                Dec(reserved),
                Text(" promised)"),
            ];
            &slots
        }
    };
    let made = SLOTS.with(thread, |slots| slots.made);
    let used;
    let reason: &[Piece] = match why {
        None if outcome == Outcome::Made => &[Text("; a slot made")],
        None => &[],
        Some(NotMade::Format) => &[Text("; no new slot: none for its format")],
        Some(NotMade::Leaving) => &[Text("; no new slot: a match loads")],
        Some(NotMade::Refused) => &[Text("; no new slot: the pool or the device gave none")],
        Some(NotMade::Budget) => {
            used = [
                Text("; no new slot: "),
                Dec((made >> 20) as u32),
                Text(" of "),
                Dec((MATCH_BUDGET >> 20) as u32),
                Text(" MiB used"),
            ];
            &used
        }
    };
    let line: [&[Piece]; 7] = [
        &[Text("texture "), Text(path), Text(" asks ")],
        &size(want.wanted),
        &[Text(" "), format, Text(", has ")],
        &size(got),
        &[Text(": ")],
        pool,
        reason,
    ];
    if warn {
        console::game_warning(thread, game_text(&line).c_str());
    }
    parts(&[&[Text("texture_pool: ")], line[0], line[1], line[2], line[3], line[4], line[5], line[6]]);
}

/// The map has loaded (the match's streaming had nothing left to load for the first time): how
/// many textures the last batch left below the size they ask, and by how much; a warning when
/// any is.
fn summary(thread: &Thread, made: u64) {
    let Below([one, two, more]) = BELOW.with(thread, |below| *below);
    let budget = [Text("; new slots "), Dec((made >> 20) as u32), Text(" of "), Dec((MATCH_BUDGET >> 20) as u32), Text(" MiB")];
    let short = [
        Text("textures: the map has loaded, "),
        Dec(one + two + more),
        Text(" below the size they ask ("),
        Dec(one),
        Text(" one size down, "),
        Dec(two),
        Text(" two, "),
        Dec(more),
        Text(" three or more)"),
    ];
    let line: [&[Piece]; 2] = if one + two + more > 0 {
        [&short, &budget]
    } else {
        [&[Text("textures: the map has loaded, every one at the size it asks")], &budget]
    };
    let text = game_text(&line);
    if one + two + more > 0 {
        console::game_warning(thread, text.c_str());
    } else {
        console::game_line(thread, text.c_str());
    }
    parts(&[&[Text("texture_pool: ")], line[0], line[1]]);
}

fn size(level: Level) -> [Piece<'static>; 3] {
    [Dec(level.width), Text("x"), Dec(level.height)]
}

/// SKHID_TEXTURE_STREAMING_LOG as the game was started with it, read at the first request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switch {
    Unread,
    Off,
    On,
}

static LOG: GameCell<Switch> = GameCell::new(Switch::Unread);

fn log_on(thread: &Thread) -> bool {
    let switch = match LOG.get(thread) {
        Switch::Unread => {
            let mut room = [0u8; 8];
            let len = crate::vostok::renderer::get_environment(thread, c"SKHID_TEXTURE_STREAMING_LOG", &mut room);
            let value = room.get(..len).unwrap_or(&[]);
            let read = if value.eq_ignore_ascii_case(b"on") || value == b"1" { Switch::On } else { Switch::Off };
            LOG.set(thread, read);
            read
        }
        known => known,
    };
    switch == Switch::On
}

/// A dispatch consumes the previous worker's answer and launches the next
/// worker for the current eye. Only that next answer belongs to the cut.
#[derive(Clone, Copy)]
enum View {
    Steady([f32; 3]),
    Cut([f32; 3]),
}

impl View {
    fn advance(last: Option<Self>, eye: [f32; 3]) -> (Self, bool) {
        let Some(view) = last else { return (Self::Steady(eye), false) };
        let (Self::Steady(old) | Self::Cut(old)) = view;
        if cut(old, eye) {
            (Self::Cut(eye), false)
        } else {
            (Self::Steady(eye), matches!(view, Self::Cut(_)))
        }
    }
}

/// A camera cut between two launches: the eye moved more than the sun shadow cut distance
/// (2 m). A busy streamer can go several frames between launches; patch 137 holds an idle one
/// up to its HOLD_MS (50 ms), in which a player's eye moves far less than 2 m.
pub(crate) fn cut(from: [f32; 3], to: [f32; 3]) -> bool {
    const CUT_METRES: f32 = 2.0;
    let [x, y, z] = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    x * x + y * y + z * z > CUT_METRES * CUT_METRES
}

static VIEW: Lock<Option<(SceneKey, View)>> = Lock::new(None);

pub(crate) fn clear_view(thread: &Thread) {
    VIEW.with(thread, |v| *v = None);
}

pub fn on_dispatch(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    let Some((mut batch, scene, eye)) = Dispatch::at_site(ctx) else {
        clear_view(thread);
        return Flow::Continue;
    };
    let loads = batch.requests().is_some_and(|requests| !requests.indices().is_empty());
    turn(thread, if loads { Event::Loads(scene) } else { Event::Idle(scene) });
    if !matches!(SLOTS.with(thread, |slots| slots.phase), Phase::Filling(_) | Phase::Match) {
        clear_view(thread);
        return Flow::Continue;
    }
    let returning = VIEW.with(thread, |last| {
        let old = last.filter(|(key, _)| *key == scene).map(|(_, view)| view);
        let (now, returning) = View::advance(old, eye);
        *last = Some((scene, now));
        returning
    });
    if returning && let Some(mut requests) = batch.requests() {
        expedite(&mut requests);
    }
    Flow::Continue
}

/// Patch 327 already asks one mip ahead. For a larger jump, exchange
/// submission order with an earlier reduction whose destination uses at
/// least as many bytes. No other upgrade moves back. Both cursors only
/// advance, so even a full vector takes at most two passes.
fn expedite(requests: &mut Requests<'_>) {
    // process_ready_streaming_textures normally handles up to four per
    // frame (0x154A9B). Leave a single group alone and move at most one group.
    const PER_FRAME: usize = 4;
    let indices = requests.indices();
    if indices.len() <= PER_FRAME {
        return;
    }
    let mut next = 0;
    let mut moved = 0;
    for later in indices.skip(1) {
        let up = requests.get(later);
        if up.array_size != 1 || up.wanted.mips.saturating_sub(up.resident.mips) < 2 {
            continue;
        }
        let Some(bytes) = slot_bytes(up.wanted, up.format) else { continue };
        while next < later {
            let earlier = next;
            next += 1;
            let down = requests.get(earlier);
            if down.array_size == 1
                && down.wanted.mips < down.resident.mips
                && slot_bytes(down.wanted, down.format).is_some_and(|cost| cost >= bytes)
            {
                requests.exchange(earlier, later);
                moved += 1;
                if moved == PER_FRAME {
                    return;
                }
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(width: u32, height: u32, mips: u32) -> Level {
        Level { width, height, mips }
    }

    #[test]
    fn the_sizes_between_nearest_the_wanted_first() {
        let got: Vec<Level> = between(level(64, 64, 5), level(2048, 2048, 10)).collect();
        assert_eq!(got, [level(1024, 1024, 9), level(512, 512, 8), level(256, 256, 7), level(128, 128, 6)]);
        let got: Vec<Level> = between(level(256, 128, 6), level(2048, 1024, 9)).collect();
        assert_eq!(got, [level(1024, 512, 8), level(512, 256, 7)]);
        // for fewer mips: the smallest above the wanted first
        let got: Vec<Level> = between(level(2048, 2048, 10), level(64, 64, 5)).collect();
        assert_eq!(got, [level(128, 128, 6), level(256, 256, 7), level(512, 512, 8), level(1024, 1024, 9)]);
    }

    #[test]
    fn slot_bytes_of_bc1_and_bc3() {
        assert_eq!(slot_bytes(level(2048, 2048, 1), 0x46), Some(2 << 20));
        assert_eq!(slot_bytes(level(2048, 2048, 12), 0x46), Some(2_796_216));
        assert_eq!(slot_bytes(level(1024, 512, 2), 0x4C), Some(512 << 10 | 128 << 10));
        assert_eq!(slot_bytes(level(64, 64, 1), 0x1C), None);
    }

    #[test]
    fn none_for_one_mip_more_or_fewer() {
        assert_eq!(between(level(1024, 1024, 9), level(2048, 2048, 10)).count(), 0);
        assert_eq!(between(level(2048, 2048, 10), level(1024, 1024, 9)).count(), 0);
        assert_eq!(between(level(512, 512, 8), level(512, 512, 8)).count(), 0);
    }

    /// The phases a game goes through for `events`, and what each turn left to do.
    fn turns(slots: &mut Slots, events: &[Event]) -> Vec<Action> {
        events.iter().map(|&event| slots.turn(event).1).collect()
    }

    #[test]
    fn the_slots_follow_what_is_shown() {
        use Event::*;
        let (lobby, map) = (SceneKey::at(0x1000), SceneKey::at(0x2000));
        let mut slots = Slots { phase: Phase::Lobby(LobbyMade::NONE), made: 0 };
        // the lobby's batches tell it nothing
        turns(&mut slots, &[Loads(lobby), Idle(lobby), Shown, Closed]);
        assert_eq!(slots.phase, Phase::Lobby(LobbyMade::NONE));
        // a match: the loading screen, the lobby hidden
        assert_eq!(turns(&mut slots, &[Loading]), [Action::Nothing]);
        assert_eq!(slots.phase, Phase::Leaving(LobbyMade::NONE));
        assert_eq!(turns(&mut slots, &[Idle(lobby), Loads(lobby), Hidden(Some(map))]), [Action::Nothing, Action::Nothing, Action::HandOver(0)]);
        assert_eq!(slots.phase, Phase::Entering(Some(map)));
        // the lobby's last batch, the map's first (nothing asked yet), its requests, nothing
        // left to load: the summary once, at the map's own idle batch
        assert_eq!(turns(&mut slots, &[Loads(lobby), Idle(map), Loads(map), Loads(map), Idle(lobby), Idle(map), Idle(map), Loads(map)]), [
            Action::Nothing, Action::Nothing, Action::Nothing, Action::Nothing, Action::Nothing, Action::Summary, Action::Nothing, Action::Nothing,
        ]);
        // the lobby hidden once the map has loaded under the loading screen: nothing changes
        assert_eq!(turns(&mut slots, &[Hidden(Some(map))]), [Action::Nothing]);
        assert_eq!(slots.phase, Phase::Match);
        // its end, and the lobby again
        assert_eq!(turns(&mut slots, &[Closed, Shown]), [Action::Nothing, Action::Nothing]);
        assert_eq!(slots.phase, Phase::Lobby(LobbyMade::NONE));
        // a match closed under its loading screen: the lobby stays, with its own slots
        turns(&mut slots, &[Loading, Closed]);
        assert_eq!(slots.phase, Phase::Lobby(LobbyMade::NONE));
    }

    #[test]
    fn each_phase_makes_slots_for_what_is_shown() {
        let slot = slot_bytes(level(2048, 2048, 10), 0x4C).unwrap();
        let mut slots = Slots { phase: Phase::Lobby(LobbyMade::NONE), made: 0 };
        // the lobby: its own, counted with its pool
        assert_eq!(slots.source(slot), Ok(Source::Lobby));
        slots.count(Some(PoolRef::at(0x1000)), slot, Source::Lobby);
        slots.count(Some(PoolRef::at(0x1000)), slot, Source::Lobby);
        assert_eq!((slots.made, lobby_bytes(&slots)), (0, 2 * slot));
        // under the loading screen: none
        slots.turn(Event::Loading);
        assert_eq!(slots.source(slot), Err(NotMade::Leaving));
        // hidden with the two still held (a texture of the match in them): they are the match's
        assert_eq!(slots.turn(Event::Hidden(None)), (Phase::Entering(None), Action::HandOver(2 * slot)));
        assert_eq!((slots.made, lobby_bytes(&slots)), (2 * slot, 0));
        // by the login menu, before the first level had a scene; then the match is built
        let map = Some(SceneKey::at(0x2000));
        assert_eq!(slots.turn(Event::Hidden(map)), (Phase::Entering(map), Action::Nothing));
        // the match: its own, to its budget, whatever the lobby did
        assert_eq!(slots.source(slot), Ok(Source::Match));
        slots.count(Some(PoolRef::at(0x2000)), slot, Source::Match);
        assert_eq!(slots.made, 3 * slot);
        slots.made = MATCH_BUDGET - slot + 1;
        assert_eq!(slots.source(slot), Err(NotMade::Budget));
        // a slot asked for the lobby and made after the lobby was hidden stays
        slots.made = 0;
        slots.count(Some(PoolRef::at(0x1000)), slot, Source::Lobby);
        assert_eq!(slots.made, slot);
        // the lobby past its own budget makes one that stays
        let mut full = LobbyMade::NONE;
        full.0[0] = Some((PoolRef::at(0x3000), (LOBBY_BUDGET / slot) as u32, slot));
        let slots = Slots { phase: Phase::Lobby(full), made: 0 };
        assert_eq!(slots.source(slot), Ok(Source::Match));
    }

    fn lobby_bytes(slots: &Slots) -> u64 {
        match slots.phase {
            Phase::Lobby(made) | Phase::Leaving(made) => made.bytes(),
            Phase::Entering(_) | Phase::Filling(_) | Phase::Match => 0,
        }
    }

    #[test]
    fn a_batch_counts_the_textures_left_below() {
        let mut below = Below::default();
        [1, 1, 2, 3, 5].into_iter().for_each(|sizes| below.note(sizes));
        assert_eq!(below, Below([2, 1, 2]));
    }

    #[test]
    fn only_a_settled_cut_advances_upgrades() {
        let mut last = None;
        let mut dispatch = |eye| {
            let (now, returning) = View::advance(last, eye);
            last = Some(now);
            returning
        };
        for x in 0..100 {
            assert!(!dispatch([x as f32, 0.0, 0.0]));
        }
        assert!(!dispatch([99.0, 2.0, 0.0]));
        assert!(!dispatch([99.0, 2.0, 12.0]));
        assert!(!dispatch([99.0, 8.0, 12.0]));
        assert!(dispatch([99.0, 8.0, 12.1]));
        assert!(!dispatch([99.0, 8.0, 12.1]));
    }
}
