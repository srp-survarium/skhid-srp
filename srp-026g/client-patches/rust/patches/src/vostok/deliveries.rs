//! What is remembered of each battery of a match in the game's memory, for patch 509 (deliveries): the ten records of its
//! `victory_item_event_manager`, a part of the match's statistics (patch 505), which alone ask it. A battery's life
//! (patch 92) follows its record in a world. All on the match's own thread.
//!
//! Every field is fields_026g.tsv's, every function engine_026g.tsv's.

use game_core::deliveries::{Battery, Deed, Teams, Way};
use game_core::statistics::{Cell, Kit, Place, Team};
use game_core::tickets::Side;

use super::artefact_hunt::RuleReader;
use super::batteries::{Batteries, battery_at};
use super::carry_runtime::{read_bytes, write_bytes};
use super::hook::Thread;
use super::match_statistics::Kept;
use super::parse::Reader;
use super::saving::Saving;
use super::statistics::{self, BATTERIES, Delivery, SavedBattery};
use super::world::{floats, read, write_floats};
use crate::{battery_progress, raw};

/// Whose a battery is that was in no container yet.
const NOBODYS: u32 = 3;
/// Who found or took a battery that nobody did.
const NOBODY: u8 = u8::MAX;

type Carried = [[f32; Kit::COUNT]; Place::COUNT];

/// The records of a match's batteries.
#[derive(Clone, Copy)]
pub(super) struct Deliveries(raw::VictoryItemEventManager);

impl Deliveries {
    /// # Safety
    /// The statistics are live, on the match's thread.
    pub(super) unsafe fn of(shared: raw::SharedStatistics) -> Deliveries {
        // SAFETY: the caller's; the records are a part of them.
        Deliveries(unsafe { shared.victory_items() })
    }

    /// The match's rule, in a mode whose batteries are counted.
    fn rule(self) -> Option<Batteries> {
        // SAFETY: `of`'s contract; the rule lives while the match does.
        unsafe { self.0.rule().map(|rule| Batteries::of(Some(rule))) }
    }

    pub(super) fn are_counted(self) -> bool {
        self.rule().is_some()
    }

    fn record(self, index: usize) -> raw::VictoryItemStatus {
        assert!(index < BATTERIES, "deliveries: a battery's record");
        // SAFETY: `of`'s contract; there are [`BATTERIES`] records.
        unsafe { self.0.records().at(index) }
    }

    fn life(self, index: usize) -> statistics::Battery {
        statistics::Batteries::of(self.0).battery(index)
    }

    /// Nobody found or took any yet.
    pub(super) fn begin(self) {
        for record in (0..BATTERIES).map(|index| self.record(index)) {
            // SAFETY: a record.
            unsafe {
                record.first_finder().write(NOBODY);
                record.last_taker().write(NOBODY);
            }
        }
    }

    /// No match is on.
    pub(super) fn clear(self) {
        for record in (0..BATTERIES).map(|index| self.record(index)) {
            // SAFETY: a record.
            unsafe {
                record.carried().cast::<Carried>().write(Battery::NOT_CARRIED);
                record.owner().write(NOBODYS);
            }
        }
        // SAFETY: `of`'s contract.
        unsafe {
            self.0.set_rule(None);
            self.0.set_options(None);
        }
    }

    /// A match with batteries begins.
    ///
    /// # Safety
    /// Its live rule and options.
    pub(super) unsafe fn start(self, thread: &Thread, options: Option<raw::MatchOptions>, rule: raw::GatherVictoryItemsRuleCore) {
        // SAFETY: the caller's, and `of`'s contract.
        let batteries = unsafe {
            self.0.set_rule(Some(rule));
            self.0.set_options(options);
            Batteries::of(Some(rule))
        };
        let [first, second] = Side::BOTH.map(|side| batteries.container_of(side));
        // SAFETY: `of`'s contract.
        unsafe {
            write_floats(self.0.container_0(), first);
            write_floats(self.0.container_1(), second);
        }
        battery_progress::begun(thread, statistics::Batteries::of(self.0));
        let way = Way::between(first, second);
        for (index, battery) in batteries.all().enumerate() {
            // SAFETY: a live battery, and its record.
            unsafe { write_floats(self.record(index).nearest(), [way.starts(battery_at(battery)); 2]) };
        }
    }

    fn way(self) -> Way {
        // SAFETY: `of`'s contract.
        unsafe { Way::between(floats(self.0.container_0()), floats(self.0.container_1())) }
    }

    fn teams(self) -> Teams {
        // SAFETY: `of`'s contract; a match has its options, with a team of every place.
        unsafe {
            let options = self.0.options().expect("deliveries: a match's options");
            let first = options.first_place();
            Teams { of: core::array::from_fn(|place| Team(read(first.at(place).team()))), places: read(options.places()) }
        }
    }

    /// A player does something with a battery.
    pub(super) fn told(self, thread: &Thread, kept: Kept, item: raw::Item, cell: Cell, deed: Deed) {
        let mut all = self.rule().into_iter().flat_map(Batteries::all).enumerate();
        let its = all.find(|(_, battery)| battery.address() == item.address());
        let (index, battery) = its.expect("deliveries: one of the match's batteries");
        let (record, teams) = (self.record(index), self.teams());
        let team = teams.of[cell.place.index()];
        let side = Side::of(team).expect("deliveries: whose container");
        let mut now = battery_of(record);
        // SAFETY: a battery of the live rule.
        let at = || self.way().is_at(unsafe { battery_at(battery) });
        if now.told(deed, cell, side, at, &teams, &mut |cell, event, amount| kept.add(cell, event, amount)) {
            battery_progress::delivered(thread, &Delivery { battery: self.life(index), into: team, teams, kept });
        }
        keep(record, &now);
    }

    /// How many of the records are the rule's batteries'.
    fn count(self) -> usize {
        self.rule().map_or(0, |rule| rule.all().count())
    }

    pub(super) fn save(self, thread: &Thread, out: &Saving<'_>, native: raw::BufferWriter) {
        for index in 0..self.count() {
            let (record, places) = (self.record(index), usize::from(self.teams().places));
            let battery = battery_of(record);
            for kit in Kit::all() {
                let carried = |place: Place| battery.carried[place.index()][kit.index()];
                let who = || Place::all().take(places).filter(|&place| carried(place) > 0.0);
                out.u32(c"players_mask", who().fold(0, |mask, place| mask | 1 << place.get()));
                who().for_each(|place| out.f32(c"item_status.carried_distances[ j ][ preset ]", carried(place)));
            }
            out.f32(c"item_status.nearest_positions[ team_1 ]", battery.nearest[0]);
            out.f32(c"item_status.nearest_positions[ team_2 ]", battery.nearest[1]);
            out.u8(c"static_cast< u8 >( item_status.owner_team )", battery.owner.map_or(NOBODYS, |team| team.0) as u8);
            out.u8(c"item_status.first_finder", battery.finder.map_or(NOBODY, Place::get));
            let life = battery_progress::saved(thread, self.life(index));
            let (bytes, length) = SavedBattery { life, taker: battery.taker }.encode();
            write_bytes(native, &bytes[..length]);
        }
    }

    pub(super) fn load(self, thread: &Thread, from: &RuleReader<'_>, native: raw::BufferReader) {
        for index in 0..self.count() {
            let places = usize::from(self.teams().places);
            let read_one = |from: &mut Reader<'_>| {
                let mut carried = Battery::NOT_CARRIED;
                for kit in Kit::all() {
                    let who = from.u32()?;
                    for place in Place::all().take(places).filter(|place| who >> place.get() & 1 != 0) {
                        carried[place.index()][kit.index()] = from.f32()?;
                    }
                }
                let nearest = [from.f32()?, from.f32()?];
                let owner = u32::from(from.u8()?);
                Some(Battery {
                    carried,
                    nearest,
                    owner: (owner != NOBODYS).then_some(Team(owner)),
                    finder: Place::new(from.u8()?),
                    taker: None,
                })
            };
            let battery = from.parse(read_one).expect("deliveries: a world with every battery's");
            let saved = SavedBattery::read(|| Some(read_bytes::<1>(native)?[0])).unwrap_or(SavedBattery::EMPTY);
            keep(self.record(index), &Battery { taker: saved.taker, ..battery });
            battery_progress::loaded(thread, self.life(index), saved.life);
        }
    }
}

fn battery_of(record: raw::VictoryItemStatus) -> Battery {
    // SAFETY: a record of `Deliveries::record`.
    unsafe {
        let owner = read(record.owner());
        Battery {
            carried: record.carried().cast::<Carried>().read(),
            nearest: floats(record.nearest()),
            owner: (owner != NOBODYS).then_some(Team(owner)),
            finder: Place::new(read(record.first_finder())),
            taker: Place::new(read(record.last_taker())),
        }
    }
}

fn keep(record: raw::VictoryItemStatus, battery: &Battery) {
    // SAFETY: as `battery_of`.
    unsafe {
        record.carried().cast::<Carried>().write(battery.carried);
        write_floats(record.nearest(), battery.nearest);
        record.owner().write(battery.owner.map_or(NOBODYS, |team| team.0));
        record.first_finder().write(battery.finder.map_or(NOBODY, Place::get));
        record.last_taker().write(battery.taker.map_or(NOBODY, Place::get));
    }
}
