//! The statistics of a match in the game's memory, for patch 505 (match_statistics): the handler the game tells of every
//! event, its shared statistics, which a world saves, and each place's record in them. All on the match's own thread.

use core::num::NonZeroU32;

use engine_math::GameTime;
use game_core::deliveries::Deed;
use game_core::statistics::{self as rule, Cell, Event, Kill, Kit, Match, Place, Recent, Stock, Team, total};

use super::artefact_hunt::RuleReader;
use super::context::{Context, Reg};
use super::deliveries::Deliveries;
use super::freeze;
use super::hook::Thread;
use super::parse::Reader;
use super::saving::Saving;
use super::weapon_stats::{Killed, Loading, Saving as SavingWeapons, Statistics, of_grenades};
use super::world::{floats, read};
use crate::raw::{self, site};
use crate::{departed, weapon_stats};

/// A match's statistics.
#[derive(Clone, Copy)]
pub(super) struct Kept {
    handler: raw::BaseGameStatisticsHandler,
    shared: raw::SharedStatistics,
}

impl Kept {
    /// # Safety
    /// `shared` is live, on the thread that counts in it.
    pub(super) unsafe fn of(shared: raw::SharedStatistics) -> Kept {
        // SAFETY: the only shared statistics are a handler's.
        Kept { handler: unsafe { shared.handler() }, shared }
    }

    /// # Safety
    /// As `of`.
    pub(super) unsafe fn told(handler: Option<raw::BaseGameStatisticsHandler>) -> Kept {
        let handler = handler.expect("statistics: whose");
        // SAFETY: the caller's.
        Kept { handler, shared: unsafe { handler.shared() } }
    }

    fn record(self, place: Place) -> raw::PlayerSharedStatistics {
        // SAFETY: `of`'s contract; there is a record of every place.
        unsafe { self.shared.players().at(place.index()) }
    }

    /// Nobody did a place any damage.
    fn forget_damage_to(self, place: u8) {
        let place = Place::new(place).expect("statistics: whose damage");
        // SAFETY: `of`'s contract.
        unsafe { self.record(place).received().cast::<[[f32; Kit::COUNT]; Place::COUNT]>().write(Recent::NOTHING.received) }
    }

    /// What a place counts of an event in a kit.
    pub(super) fn counted(self, cell: Cell, event: Event) -> u16 {
        // SAFETY: `of`'s contract.
        unsafe { read(self.record(cell.place).events().at(event.cell(cell.kit)).count()) }
    }

    fn set_counted(self, cell: Cell, event: Event, count: u16) {
        // SAFETY: `of`'s contract.
        unsafe { self.record(cell.place).events().at(event.cell(cell.kit)).count().write(count) }
    }

    fn weight(self, event: Event) -> f32 {
        // SAFETY: `of`'s contract; the options are kept while the match is played, and points are given only then.
        unsafe { read(self.handler.options().expect("statistics: a match's options").event_weights().add(event as usize)) }
    }

    fn points(self, place: Place) -> u16 {
        // SAFETY: `of`'s contract; there are points of every place.
        unsafe { read(self.handler.scores().add(place.index())) }
    }

    /// The place has these points; the hud hears of it when they are others.
    fn set_points(self, place: Place, points: u16) {
        if points != self.points(place) {
            // SAFETY: as `points`.
            unsafe { self.handler.scores().add(place.index()).write(points) };
            self.tell(place);
        }
    }

    fn tell(self, place: Place) {
        // SAFETY: `of`'s contract; who hears of points was put there by the game.
        unsafe {
            let hud = self.handler.score_listener();
            if read(hud.function()) != 0 {
                raw::engine_tell_score(Some(hud), u32::from(place.get()), u32::from(self.points(place)));
            }
        }
    }

    fn score(self, place: Place, event: Event, amount: u16) {
        self.set_points(place, self.points(place).wrapping_add(event.points(amount, self.weight(event))));
    }

    /// Counts an event in a place's record and its score.
    pub(super) fn add(self, cell: Cell, event: Event, amount: u16) {
        // SAFETY: `of`'s contract.
        unsafe {
            let newbee = self.record(cell.place).newbee();
            newbee.write(event.newbee(read(newbee)));
        }
        self.set_counted(cell, event, self.counted(cell, event).wrapping_add(amount));
        self.score(cell.place, event, amount);
    }

    /// Nothing has happened: no match is on.
    fn empty(self) {
        // SAFETY: `of`'s contract.
        unsafe {
            for index in 0..2 {
                self.shared.team_points().add(index).write(0);
                self.shared.team_victory_items().add(index).write(0);
                self.shared.players_left().add(index).write(0);
            }
            self.shared.present().write(0);
            self.shared.winner().write(NO_MATCH);
            self.shared.places().write(0);
            self.shared.set_options(None);
        }
        for place in Place::all() {
            for (event, kit) in Event::ALL.into_iter().flat_map(|event| Kit::all().map(move |kit| (event, kit))) {
                self.set_counted(Cell { place, kit }, event, 0);
            }
            self.set_recent(place, &Recent::NOTHING);
            // SAFETY: as above.
            unsafe { self.record(place).newbee().write(0.0) };
        }
    }

    fn recent_of(self, place: Place) -> Recent {
        let record = self.record(place);
        // SAFETY: `of`'s contract; a record's arrays are of every place, and of every kit.
        unsafe {
            Recent {
                received: read(record.received().cast()),
                hits: read(record.hits().cast::<[u32; Place::COUNT]>()).map(NonZeroU32::new),
                last_hit: nobody_or(read(record.last_hit())),
                last_kill: NonZeroU32::new(read(record.last_kill())),
                killstreak: read(record.killstreak()),
                longest_killstreak: read(record.longest_killstreak()),
            }
        }
    }

    fn set_recent(self, place: Place, recent: &Recent) {
        let record = self.record(place);
        let time = |time: Option<NonZeroU32>| time.map_or(0, NonZeroU32::get);
        // SAFETY: as `recent_of`.
        unsafe {
            record.received().cast::<[[f32; Kit::COUNT]; Place::COUNT]>().write(recent.received);
            record.hits().cast::<[u32; Place::COUNT]>().write(recent.hits.map(time));
            record.last_hit().write(recent.last_hit.map_or(NOBODY, Place::get));
            record.last_kill().write(time(recent.last_kill));
            record.killstreak().write(recent.killstreak);
            record.longest_killstreak().write(recent.longest_killstreak);
        }
    }
}

impl Match for Kept {
    fn places(&self) -> impl Iterator<Item = Place> + Clone + 'static {
        // SAFETY: `of`'s contract.
        Place::all().take(usize::from(unsafe { read(self.shared.places()) }))
    }

    fn team(&self, place: Place) -> Team {
        // SAFETY: `of`'s contract; the options have every place, and are kept from a match's start on.
        unsafe { Team(read(self.shared.options().expect("statistics: a match's teams").first_place().at(place.index()).team())) }
    }

    fn recent(&self, place: Place) -> Recent {
        self.recent_of(place)
    }

    fn remember(&mut self, place: Place, recent: &Recent) {
        self.set_recent(place, recent);
    }

    fn count(&mut self, cell: Cell, event: Event, amount: u16) {
        self.add(cell, event, amount);
    }
}

/// The game's number for no place.
const NOBODY: u8 = 0xFF;
/// The winner before the first match,
const NO_MATCH: u32 = 0xFF;
/// and while one is played.
const UNDECIDED: u32 = 3;

fn nobody_or(place: u8) -> Option<Place> {
    (place != NOBODY).then(|| Place::new(place).expect("statistics: a place"))
}

fn cell(place: u8, kit: u8) -> Cell {
    Cell::new(place, kit).expect("statistics: a place and its kit")
}

/// Who did something, by the numbers of a place, which may be nobody, and of its kit.
fn cell_or(place: u8, kit: u8) -> Option<Cell> {
    (place != NOBODY).then(|| cell(place, kit))
}

/// The game makes them, in their memory. Nobody is in a match yet: the original's constructor leaves who is as the memory
/// was (0x2F4B40..0x2F4C11 write no +31C4h), and a world has it (docs/PLAN-RUST-ENGINE.md, Differences).
pub fn make(ctx: &mut Context<'_>) {
    // SAFETY: at the constructor's start EDI is its memory, a handler's. The batteries' code of the game told its events to
    // a function of its own; now there is none.
    let kept = unsafe {
        let shared = site::statistics_make::statistics(ctx).expect("statistics: their memory");
        shared.victory_items().counter().write(0);
        shared.active().write(0);
        let deliveries = Deliveries::of(shared);
        deliveries.begin();
        deliveries.clear();
        for place in Place::all() {
            shared.players().at(place.index()).idle().write(0);
        }
        shared.listener().function().write(0);
        Kept::of(shared)
    };
    kept.empty();
    weapon_stats::zeroed(ctx.thread(), Statistics::of(kept.shared));
    departed::zeroed(ctx.thread(), Statistics::of(kept.shared));
    ctx.set_reg(Reg::Eax, kept.shared.address());
}

/// They are empty again, between two matches.
pub fn clear(ctx: &mut Context<'_>) {
    // SAFETY: at clear's start ESI is a handler.
    unsafe {
        let kept = Kept::told(site::statistics_clear::handler(ctx));
        Deliveries::of(kept.shared).clear();
        kept.empty();
        for place in Place::all() {
            kept.handler.scores().add(place.index()).write(0);
        }
        kept.handler.set_core(None);
        kept.handler.set_options(None);
        kept.handler.places().write(0);
        weapon_stats::zeroed(ctx.thread(), Statistics::of(kept.shared));
        departed::zeroed(ctx.thread(), Statistics::of(kept.shared));
    }
}

/// The type of the rule that has batteries.
const BATTERIES_RULE: u32 = 1;

/// A match begins.
pub fn start_match(ctx: &mut Context<'_>) {
    use site::statistics_start_match as at;
    // SAFETY: at start_match's start ECX is a handler, and the core and its options are on the stack; the core's rules are
    // live, the one with batteries first of its type.
    unsafe {
        let kept = Kept::told(at::handler(ctx));
        let told = at::arguments(ctx).expect("statistics: start_match's arguments");
        let core = told.core().expect("statistics: a match's core");
        let options = told.options();
        kept.handler.set_core(Some(core));
        core.set_statistics(Some(kept.handler));
        kept.handler.set_options(options);
        // A place the late join adds has its points counted again at a load as well, so it is every place from the start.
        kept.handler.places().write(Place::COUNT as u8);
        Place::all().for_each(|place| kept.tell(place));
        kept.shared.set_options(options);
        kept.shared.winner().write(UNDECIDED);
        // Nobody is in it yet: only a team match's rule says who is (docs/PLAN-RUST-ENGINE.md, Differences).
        kept.shared.active().write(0);
        kept.shared.places().write(read(options.expect("statistics: a match's options").places()));
        let Some(first) = core.rules_begin() else { return };
        let rules = core.rules_end().and_then(|end| end.index_from(first)).unwrap_or(0);
        let batteries = (0..rules).filter_map(|index| first.at(index).rule()).find(|rule| read(rule.rule_type()) == BATTERIES_RULE);
        if let Some(rule) = batteries {
            Deliveries::of(kept.shared).start(ctx.thread(), options, rule.batteries());
        }
    }
}

/// It is over.
pub fn finish_match(ctx: &mut Context<'_>) {
    use site::statistics_finish_match as at;
    // SAFETY: at finish_match's start EAX is the places in the world, and the statistics are on the stack; the options are
    // still the match's.
    unsafe {
        let shared = at::arguments(ctx).and_then(|told| told.statistics()).expect("statistics: whose match ends");
        let mut kept = Kept::of(shared);
        shared.present().write(at::present(ctx));
        let there = read(shared.active()) | read(shared.present());
        let new = |place: Place| {
            let options = shared.options().expect("statistics: a match's options");
            read(options.first_place().at(place.index()).played()) == 0
        };
        rule::finished(&mut kept, Team(read(shared.winner())), |place| there >> place.get() & 1 != 0, new);
        if Deliveries::of(shared).are_counted() {
            Deliveries::of(shared).clear();
        }
    }
}

/// The places whose players have less than half of what pain they bear.
fn weak(core: raw::CoreWorld) -> [bool; Place::COUNT] {
    let mut weak = [false; Place::COUNT];
    for place in Place::all() {
        // SAFETY: the match's core on its own thread, whose places have live players, each with the pool every body has.
        weak[place.index()] = unsafe {
            srp_validate::Place::new(place.get()).and_then(|place| freeze::player_at(core, place)).filter(|player| read(player.alive()) != 0).is_some_and(|player| {
                let name = c"pain".as_ptr().cast();
                let model = player.damage_model().expect("statistics: a player's body");
                let pain = raw::engine_find_pool(Some(model.pools()), &name).expect("statistics: a body's pain");
                0.5 > read(pain.health()) / read(pain.maximum())
            })
        };
    }
    weak
}

/// What somebody died of, as its dictionary has it.
#[derive(Clone, Copy)]
pub(super) struct Source {
    pub(super) dict_id: u16,
    pub(super) category: u8,
}

impl Source {
    /// # Safety
    /// `entry` is a live dictionary's.
    pub(super) unsafe fn of(entry: raw::ItemEntry) -> Source {
        // SAFETY: the caller's.
        unsafe { Source { dict_id: read(entry.dict_id()), category: read(entry.category()) } }
    }
}

/// What the statistics are told of a death.
pub(super) struct Death {
    pub(super) now: GameTime,
    /// Whose doing it is, if anybody's.
    pub(super) by: Option<Cell>,
    pub(super) of: Cell,
    pub(super) headshot: bool,
    pub(super) melee: bool,
    /// Who died had a battery.
    pub(super) carrier: bool,
    pub(super) source: Option<Source>,
    pub(super) bullet: Option<raw::Bullet>,
    /// Where whose doing it is stands, if they are there, and where who died does.
    pub(super) from: Option<[f32; 3]>,
    pub(super) at: [f32; 3],
}

impl Death {
    /// # Safety
    /// `told` are on_player_killed's arguments: a bullet that lives, and two positions of its caller's.
    unsafe fn told(told: raw::PlayerKilledFrame) -> Death {
        // SAFETY: the caller's. Zeros are the position of nobody.
        unsafe {
            Death {
                now: GameTime(read(told.time())),
                by: cell_or(read(told.killer()), read(told.killer_kit())),
                of: cell(read(told.victim()), read(told.victim_kit())),
                headshot: read(told.headshot()) != 0,
                melee: read(told.melee()) != 0,
                carrier: read(told.carrier()) != 0,
                source: Some(Source { dict_id: read(told.dict_id()), category: read(told.category()) }),
                bullet: told.bullet(),
                from: Some(floats(told.killer_position())).filter(|from| *from != [0.0; 3]),
                at: floats(told.victim_position()),
            }
        }
    }
}

/// The statistics of a match; none before it and after it.
///
/// # Safety
/// `core` is a live match's, on its own thread.
unsafe fn in_core(core: raw::CoreWorld) -> Option<Kept> {
    // SAFETY: the caller's.
    unsafe { core.statistics().map(|handler| Kept::told(Some(handler))) }
}

impl Kept {
    fn killed(mut self, thread: &Thread, told: &Death) {
        // SAFETY: `of`'s contract.
        unsafe {
            weapon_stats::killed(thread, Killed::of(self.handler, told));
            let kill = Kill {
                now: told.now,
                by: told.by,
                of: told.of,
                headshot: told.headshot,
                melee: told.melee,
                grenade: told.source.is_some_and(|source| of_grenades(source.category)),
                carrier: told.carrier,
                weak: weak(self.handler.core().expect("statistics: a match's core")),
            };
            rule::killed(&mut self, &kill);
        }
    }
}

/// A player died.
///
/// # Safety
/// `core` is a live match's, on its own thread.
pub(super) unsafe fn count_kill(core: raw::CoreWorld, thread: &Thread, death: &Death) {
    // SAFETY: the caller's.
    if let Some(kept) = unsafe { in_core(core) } {
        kept.killed(thread, death);
    }
}

/// A hit took health; `first`, of a bullet that hit nobody before.
///
/// # Safety
/// `core` is a live match's, on its own thread.
pub(super) unsafe fn count_hit(core: raw::CoreWorld, by: Option<Cell>, of: Place, first: bool, melee: bool) {
    // SAFETY: the caller's.
    if let Some(mut kept) = unsafe { in_core(core) } {
        rule::hit(&mut kept, by, of, first, melee);
    }
}

/// A place did damage to another.
///
/// # Safety
/// `core` is a live match's, on its own thread.
pub(super) unsafe fn count_damage(core: raw::CoreWorld, by: Cell, of: Place, amount: f32) {
    // SAFETY: the caller's.
    if let Some(mut kept) = unsafe { in_core(core) } {
        rule::hurt(&mut kept, Some(by), of, amount);
    }
}

/// Bullets were fired.
///
/// # Safety
/// `core` is a live match's, on its own thread.
pub(super) unsafe fn count_shot(core: raw::CoreWorld, by: Cell, bullets: u16) {
    // SAFETY: the caller's.
    if let Some(kept) = unsafe { in_core(core) } {
        kept.add(by, Event::BulletFire, bullets);
    }
}

/// A player died.
pub fn killed(ctx: &mut Context<'_>) {
    use site::statistics_killed as at;
    // SAFETY: at on_player_killed's start ECX is the handler, and its 17 arguments are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("statistics: on_player_killed's arguments");
        Kept::told(at::handler(ctx)).killed(ctx.thread(), &Death::told(told));
    }
}

/// A hit took health.
pub fn hit(ctx: &mut Context<'_>) {
    use site::statistics_hit as at;
    // SAFETY: at on_player_damaged's start ECX is the handler, and its ten arguments are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("statistics: on_player_damaged's arguments");
        let by = cell_or(read(told.by()), read(told.kit()));
        let of = Place::new(read(told.of())).expect("statistics: whom it hit");
        rule::hit(&mut Kept::told(at::handler(ctx)), by, of, read(told.counted()) != 0, read(told.melee()) != 0);
    }
}

/// Bullets were fired.
pub fn fired(ctx: &mut Context<'_>) {
    use site::statistics_fired as at;
    // SAFETY: at on_player_weapon_firing's start ECX is the handler, and its five arguments are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("statistics: on_player_weapon_firing's arguments");
        Kept::told(at::handler(ctx)).add(cell(read(told.place()), read(told.kit())), Event::BulletFire, read(told.bullets()));
    }
}

/// A player did something with a battery. A mode whose batteries are its own (patch 270) has no rule here that counts them.
pub fn victory_item(ctx: &mut Context<'_>) {
    use site::statistics_victory_item as at;
    // SAFETY: at on_victory_item_event's start ECX is the handler, and its four arguments are on the stack.
    unsafe {
        let kept = Kept::told(at::handler(ctx));
        let told = at::arguments(ctx).expect("statistics: on_victory_item_event's arguments");
        let deliveries = Deliveries::of(kept.shared);
        if !deliveries.are_counted() {
            return;
        }
        let (cell, deed) = (cell(read(told.place()), read(told.kit())), Deed::of(read(told.event())));
        let change = match deed {
            Deed::Put => Some(Stock::Put),
            Deed::Take => Some(Stock::Take),
            Deed::Find | Deed::Other => None,
        };
        if let Some(change) = change {
            let stocks = kept.shared.team_victory_items().cast::<[u8; 2]>();
            stocks.write(rule::stocked(read(stocks), kept.team(cell.place), change));
        }
        deliveries.told(ctx.thread(), kept, told.battery().expect("statistics: which battery"), cell, deed);
    }
}

/// An artefact was taken.
pub fn artefact(ctx: &mut Context<'_>) {
    use site::statistics_artefact as at;
    // SAFETY: at on_artefact_taken's start ECX is the handler, and the place and its kit are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("statistics: on_artefact_taken's arguments");
        Kept::told(at::handler(ctx)).add(cell(read(told.place()), read(told.kit())), Event::Artefact, 1);
    }
}

/// A player is whole again: nobody has a share in their death.
pub fn forget_damage(ctx: &mut Context<'_>) {
    use site::statistics_forget_damage as at;
    // SAFETY: at the function's start ECX is the handler, and the place is on the stack.
    unsafe {
        let place = read(at::arguments(ctx).expect("statistics: whose damage").place());
        Kept::told(at::handler(ctx)).forget_damage_to(place);
    }
}

/// A player of a match is whole again: nobody has a share in their death.
///
/// # Safety
/// `core` is a live match's, on its own thread.
pub(super) unsafe fn forget_damage_to(core: raw::CoreWorld, place: u8) {
    // SAFETY: the caller's.
    if let Some(kept) = unsafe { in_core(core) } {
        kept.forget_damage_to(place);
    }
}

/// A place did damage to another.
pub fn damage(ctx: &mut Context<'_>) {
    use site::statistics_damage as at;
    // SAFETY: at add_received_damage's start ECX is the handler, and its four arguments are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("statistics: add_received_damage's arguments");
        let by = cell_or(read(told.by()), read(told.kit()));
        let of = Place::new(read(told.of())).expect("statistics: whose damage");
        rule::hurt(&mut Kept::told(at::handler(ctx)), by, of, read(told.amount()));
    }
}

/// A trap hit somebody.
pub fn trap(ctx: &mut Context<'_>) {
    use site::statistics_trap as at;
    // SAFETY: at on_trap_hit's start ECX is the handler, and its four arguments are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("statistics: on_trap_hit's arguments");
        let of = Place::new(read(told.of())).expect("statistics: whom a trap hit");
        let by = cell(read(told.place()), read(told.kit()));
        rule::trapped(&mut Kept::told(at::handler(ctx)), GameTime(read(told.time())), by, of);
    }
}

/// An event was counted by code of the game's own.
pub fn score(ctx: &mut Context<'_>) {
    use site::statistics_score as at;
    // SAFETY: at on_event's start ECX is the handler, and its three arguments are on the stack.
    unsafe {
        let told = at::arguments(ctx).expect("statistics: on_event's arguments");
        let place = Place::new(read(told.place())).expect("statistics: whose points");
        let event = Event::at(read(told.event())).expect("statistics: an event");
        Kept::told(at::handler(ctx)).score(place, event, read(told.amount()));
    }
}

/// The bits of the places something is so of.
fn mask(so: impl Fn(Place) -> bool) -> u32 {
    Place::all().filter(|&place| so(place)).fold(0, |mask, place| mask | 1 << place.get())
}

impl Kept {
    /// Whether the place has done nothing yet, and nobody has hurt it.
    pub(super) fn is_untouched(self, place: Place) -> bool {
        let received = self.recent_of(place).received;
        Kit::all().all(|kit| Event::ALL.into_iter().all(|event| self.counted(Cell { place, kit }, event) == 0))
            && received.as_flattened().iter().all(|damage| damage.to_bits() == 0)
    }

    fn save_record(self, place: Place, out: &Saving<'_>) {
        // A kit's events have the bits of the kits before it too.
        let mut events = 0;
        for kit in Kit::all() {
            let cell = Cell { place, kit };
            events |= Event::ALL.into_iter().filter(|&event| self.counted(cell, event) > 0).fold(0, |mask, event| mask | event.bit());
            out.u32(c"events_mask", events);
            for event in Event::IN_A_BYTE.into_iter().filter(|event| events & event.bit() != 0) {
                out.u8(c"u8( events[ one_byte_events[ i ] ][ preset ] )", self.counted(cell, event) as u8);
            }
            for event in Event::IN_A_WORD.into_iter().filter(|event| events & event.bit() != 0) {
                out.u16(c"u16( events[ two_byte_events[ i ] ][ preset ] )", self.counted(cell, event));
            }
        }
        let recent = self.recent_of(place);
        for kit in Kit::all() {
            let received = |by: Place| recent.received[by.index()][kit.index()];
            out.u32(c"inflictors_mask", mask(|by| received(by) > 0.0));
            for by in Place::all().filter(|&by| received(by) > 0.0) {
                out.f32(c"received_damage[ i ][ preset ]", received(by));
            }
        }
        out.u32(c"receivers_mask", mask(|of| recent.hits[of.index()].is_some()));
        for time in recent.hits.into_iter().flatten() {
            out.u32(c"last_hit_ms[ i ]", time.get());
        }
        out.u32(c"last_killed_enemy_ms", recent.last_kill.map_or(0, NonZeroU32::get));
        out.u8(c"last_hit_enemy_id", recent.last_hit.map_or(NOBODY, Place::get));
        out.u8(c"u8( killstreak )", recent.killstreak as u8);
        // SAFETY: `of`'s contract.
        out.f32(c"newbee_bonus_player_action_coef", unsafe { read(self.record(place).newbee()) });
        out.u16(c"longest_killstreak", recent.longest_killstreak);
    }

    fn load_record(self, place: Place, from: &mut Reader<'_>) -> Option<()> {
        for kit in Kit::all() {
            let cell = Cell { place, kit };
            let events = from.u32()?;
            for event in Event::IN_A_BYTE {
                self.set_counted(cell, event, if events & event.bit() != 0 { u16::from(from.u8()?) } else { 0 });
            }
            for event in Event::IN_A_WORD {
                self.set_counted(cell, event, if events & event.bit() != 0 { from.u16()? } else { 0 });
            }
        }
        let mut recent = Recent::NOTHING;
        for kit in Kit::all() {
            let by = from.u32()?;
            for place in Place::all().filter(|place| by >> place.get() & 1 != 0) {
                recent.received[place.index()][kit.index()] = from.f32()?;
            }
        }
        let of = from.u32()?;
        for place in Place::all().filter(|place| of >> place.get() & 1 != 0) {
            recent.hits[place.index()] = NonZeroU32::new(from.u32()?);
        }
        recent.last_kill = NonZeroU32::new(from.u32()?);
        recent.last_hit = nobody_or(from.u8()?);
        recent.killstreak = u16::from(from.u8()?);
        let newbee = from.f32()?;
        recent.longest_killstreak = from.u16()?;
        self.set_recent(place, &recent);
        // SAFETY: `of`'s contract.
        unsafe { self.record(place).newbee().write(newbee) };
        Some(())
    }
}

/// Saves them in a world: every place, whatever the match's own number, so that a game which has a place more reads the
/// same; then what the weapons did (patch 165).
///
/// # Safety
/// `handler` is a live match's, on its own thread, and `writer` a world's.
pub(super) unsafe fn save(handler: raw::BaseGameStatisticsHandler, writer: raw::BufferWriter, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe {
        let kept = Kept::told(Some(handler));
        let shared = kept.shared;
        let out = Saving::of(Some(writer), c"match_statistics::save", thread);
        Place::all().for_each(|place| kept.save_record(place, &out));
        Deliveries::of(shared).save(thread, &out, writer);
        out.u16(c"m_team_points[0]", read(shared.team_points()));
        out.u16(c"m_team_points[1]", read(shared.team_points().add(1)));
        out.u8(c"m_team_victory_items[0]", read(shared.team_victory_items()));
        out.u8(c"m_team_victory_items[1]", read(shared.team_victory_items().add(1)));
        out.u8(c"(u8)m_winner_team", read(shared.winner()) as u8);
        out.u32(c"m_active_in_match_players_mask", read(shared.active()));
        let tables = SavingWeapons::of(thread, shared, writer);
        weapon_stats::save(thread, &tables);
        departed::save(thread, &tables);
    }
}

pub fn on_save(ctx: &Context<'_>) {
    use site::statistics_save as at;
    // SAFETY: at serialize's start ECX is the handler, and the writer is on the stack.
    unsafe {
        let writer = at::arguments(ctx).and_then(|told| told.writer());
        save(at::handler(ctx).expect("statistics: whose"), writer.expect("statistics: a world's writer"), ctx.thread());
    }
}

/// What follows the batteries.
struct Tail {
    points: [u16; 2],
    victory_items: [u8; 2],
    winner: u8,
    active: u32,
}

impl Tail {
    fn read(from: &mut Reader<'_>) -> Option<Tail> {
        Some(Tail {
            points: [from.u16()?, from.u16()?],
            victory_items: from.array()?,
            winner: from.u8()?,
            active: from.u32()?,
        })
    }
}

/// Loads them, and counts every place's points anew.
///
/// # Safety
/// `handler` is a live match's, on its own thread, and `native` the reader of a world's part of them.
pub(super) unsafe fn load(handler: raw::BaseGameStatisticsHandler, native: raw::BufferReader, thread: &Thread) {
    // SAFETY: the caller's.
    unsafe {
        let kept = Kept::told(Some(handler));
        let shared = kept.shared;
        let reader = RuleReader::from_raw(thread, Some(native));
        for place in Place::all() {
            reader.parse(|from| kept.load_record(place, from)).expect("statistics: a world with every place's");
        }
        Deliveries::of(shared).load(thread, &reader, native);
        let tail = reader.parse(Tail::read).expect("statistics: a world with their tail");
        shared.team_points().cast::<[u16; 2]>().write(tail.points);
        shared.team_victory_items().cast::<[u8; 2]>().write(tail.victory_items);
        shared.winner().write(u32::from(tail.winner));
        shared.active().write(tail.active);
        let tables = Loading::of(thread, shared, native);
        departed::load(thread, &tables);
        weapon_stats::load(thread, &tables);
        for place in Place::all().take(usize::from(read(kept.handler.places()))) {
            let count = |event, kit| kept.counted(Cell { place, kit }, event);
            kept.set_points(place, total(count, |event| kept.weight(event)));
        }
    }
}

pub fn on_load(ctx: &Context<'_>) {
    use site::statistics_load as at;
    // SAFETY: at deserialize's start ECX is the handler, and the reader of the world's section is on the stack.
    unsafe {
        let reader = at::arguments(ctx).and_then(|told| told.reader());
        load(at::handler(ctx).expect("statistics: whose"), reader.expect("statistics: a world's reader"), ctx.thread());
    }
}

/// The deaths and suicides counted for a place, in every kit; none for a number that is no place's.
pub(super) fn deaths(shared: raw::SharedStatistics, place: u8) -> u32 {
    let Some(place) = Place::new(place) else { return 0 };
    // SAFETY: the live statistics of the hook's world.
    let kept = unsafe { Kept::of(shared) };
    [Event::Death, Event::Suicide]
        .into_iter()
        .flat_map(|event| Kit::all().map(move |kit| u32::from(kept.counted(Cell { place, kit }, event))))
        .sum()
}
