//! What each place of a match did, and what it scores for it (0.26g `shared_statistics`, `player_shared_statistics` and
//! `base_game_statistics_handler`, 0x26D880 to 0x26DDBA and 0x2F4B40 to 0x2F5D35). A place counts its events for each of
//! its kits, and every count is worth points at once. Between the events it is remembered what a kill asks about: who hurt
//! whom, whom a player hit last, and when they last killed.

use core::num::NonZeroU32;

use engine_math::{GameTime, floor};

/// A place of the match's roster.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place(u8);

impl Place {
    /// The places statistics have, whatever the match's own number is.
    pub const COUNT: usize = 20;

    pub fn new(place: u8) -> Option<Place> {
        (usize::from(place) < Self::COUNT).then_some(Place(place))
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    /// Its bit in the words that have one of every place.
    pub fn bit(self) -> u32 {
        1 << self.0
    }

    pub fn all() -> impl Iterator<Item = Place> + Clone {
        (0..Self::COUNT as u8).map(Place)
    }
}

/// One of a place's three kits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Kit(u8);

impl Kit {
    pub const COUNT: usize = 3;
    pub const FIRST: Kit = Kit(0);

    pub fn new(kit: u8) -> Option<Kit> {
        (usize::from(kit) < Self::COUNT).then_some(Kit(kit))
    }

    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    pub fn all() -> impl Iterator<Item = Kit> + Clone {
        (0..Self::COUNT as u8).map(Kit)
    }
}

/// A place in the kit it plays: what events are counted for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cell {
    pub place: Place,
    pub kit: Kit,
}

impl Cell {
    pub const COUNT: usize = Place::COUNT * Kit::COUNT;

    pub fn new(place: u8, kit: u8) -> Option<Cell> {
        Some(Cell { place: Place::new(place)?, kit: Kit::new(kit)? })
    }

    /// Its number where the game keeps a value for every cell.
    pub fn index(self) -> usize {
        self.place.index() * Kit::COUNT + self.kit.index()
    }

    pub fn at(index: usize) -> Option<Cell> {
        Cell::new(u8::try_from(index / Kit::COUNT).ok()?, (index % Kit::COUNT) as u8)
    }
}

/// A place's side, as the match's options name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Team(pub u32);

macro_rules! events {
    ($($(#[$doc:meta])* $event:ident,)*) => {
        /// What is counted, in the game's order (its config's `match_stats_events_dict_enum`).
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Event { $($(#[$doc])* $event,)* }

        impl Event {
            pub const COUNT: usize = [$(Event::$event),*].len();
            pub const ALL: [Event; Self::COUNT] = [$(Event::$event),*];
        }
    };
}

events! {
    Kill,
    Assist,
    Death,
    Suicide,
    TeamKill,
    Artefact,
    BringVictoryItem,
    TeammateCure,
    /// The killed had hit a teammate who hardly stands.
    TeammateRescue,
    /// The killed had just killed.
    Revenge,
    CarrierKill,
    Participating,
    Won,
    MeleeKill,
    SilentKill,
    HeadshotKill,
    WinningTeamVictoryItems,
    StealVictoryItem,
    RecoverVictoryItem,
    VictoryItemFound,
    PutVictoryItemInContainer,
    TrapHit,
    BulletFire,
    BulletHit,
    SoloDelivery,
    GrenadeKill,
    StolenAndDelivered,
    NewPlayerMatch,
}

/// What a player's kills and deaths make of a new player's bonus: from one bound to the other.
const NEWBEE_MOST: f32 = 5.0;
const NEWBEE_LEAST: f32 = -5.0;

impl Event {
    /// Those a world has a byte for; it has a word for the others.
    pub const IN_A_BYTE: [Event; 22] = {
        use Event::*;
        [
            Kill, Assist, Death, Suicide, TeamKill, Artefact, TeammateCure, TeammateRescue, Revenge, CarrierKill,
            Participating, Won, MeleeKill, SilentKill, HeadshotKill, WinningTeamVictoryItems, VictoryItemFound,
            PutVictoryItemInContainer, TrapHit, SoloDelivery, GrenadeKill, NewPlayerMatch,
        ]
    };
    pub const IN_A_WORD: [Event; 6] = {
        use Event::*;
        [BringVictoryItem, StealVictoryItem, RecoverVictoryItem, BulletFire, BulletHit, StolenAndDelivered]
    };

    pub fn at(number: u32) -> Option<Event> {
        Self::ALL.get(number as usize).copied()
    }

    /// The bit a world names it by.
    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    /// Where a kit's count of it is among a place's.
    pub fn cell(self, kit: Kit) -> usize {
        self as usize * Kit::COUNT + kit.index()
    }

    /// What one count is of the thing: a battery's way home is shared in hundredths.
    const fn unit(self) -> f32 {
        match self {
            Event::BringVictoryItem | Event::StealVictoryItem | Event::RecoverVictoryItem => 0.01,
            _ => 1.0,
        }
    }

    fn worth(self, amount: u16, weight: f32) -> f32 {
        f32::from(amount) * weight * self.unit()
    }

    /// The points for `amount` of it, by the weight the match's options give it.
    pub fn points(self, amount: u16, weight: f32) -> u16 {
        floor(self.worth(amount, weight) + 0.5) as u16
    }

    /// What it makes of a new player's bonus.
    pub fn newbee(self, bonus: f32) -> f32 {
        match self {
            Event::Death if bonus + 1.0 > NEWBEE_MOST => NEWBEE_MOST,
            Event::Death => bonus + 1.0,
            Event::Kill if NEWBEE_LEAST > bonus - 1.0 => NEWBEE_LEAST,
            Event::Kill => bonus - 1.0,
            _ => bonus,
        }
    }
}

/// A place's points for all it did, by its kits' counts of each event and the events' weights.
pub fn total(counts: impl Fn(Event, Kit) -> u16, weight: impl Fn(Event) -> f32) -> u16 {
    let points = Event::ALL.into_iter().fold(0.0, |sum, event| {
        let amount = Kit::all().fold(0, |amount: u16, kit| amount.wrapping_add(counts(event, kit)));
        event.worth(amount, weight(event)) + sum
    });
    floor(points + 0.5) as u16
}

/// What the next kill asks about of a place. A time is none until there is one: the game's is 0 then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recent {
    /// The damage each cell did to it since it was last forgotten.
    pub received: [[f32; Kit::COUNT]; Place::COUNT],
    /// When it last hit each place, and whom it hit last. Only its traps are counted.
    pub hits: [Option<NonZeroU32>; Place::COUNT],
    pub last_hit: Option<Place>,
    pub last_kill: Option<NonZeroU32>,
    /// The enemies it killed in this life, and the most in one.
    pub killstreak: u16,
    pub longest_killstreak: u16,
}

/// How long a hit or a kill is remembered, ms.
const LATELY: u32 = 2_000;

fn lately(then: Option<NonZeroU32>, now: GameTime) -> bool {
    GameTime(then.map_or(0, NonZeroU32::get)).after(LATELY).0 >= now.0
}

impl Recent {
    pub const NOTHING: Recent = Recent {
        received: [[0.0; Kit::COUNT]; Place::COUNT],
        hits: [None; Place::COUNT],
        last_hit: None,
        last_kill: None,
        killstreak: 0,
        longest_killstreak: 0,
    };

    /// The place it hit last died: before it was whom it hit before.
    fn forget(&mut self, dead: Place) {
        self.hits[dead.index()] = None;
        let hit = Place::all().filter(|place| self.hits[place.index()].is_some());
        self.last_hit = hit.reduce(|last, next| if self.hits[last.index()] < self.hits[next.index()] { next } else { last });
    }
}

/// The match that counts.
pub trait Match {
    /// The places it is played with.
    fn places(&self) -> impl Iterator<Item = Place> + Clone + 'static;
    fn team(&self, place: Place) -> Team;
    fn recent(&self, place: Place) -> Recent;
    fn remember(&mut self, place: Place, recent: &Recent);
    /// Counts an event, with what it makes of a new player's bonus, and gives its place the points.
    fn count(&mut self, cell: Cell, event: Event, amount: u16);
}

/// How a player died.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kill {
    pub now: GameTime,
    /// Whom it is counted for: nobody for a fall or a zone.
    pub by: Option<Cell>,
    pub of: Cell,
    pub headshot: bool,
    pub melee: bool,
    pub grenade: bool,
    /// They carried a battery.
    pub carrier: bool,
    /// The players with less than half of what pain they bear.
    pub weak: [bool; Place::COUNT],
}

pub fn killed(game: &mut impl Match, kill: &Kill) {
    let dead = kill.of.place;
    let team = game.team(dead);
    game.count(kill.of, Event::Death, 1);
    match kill.by {
        None => {}
        Some(by) if by.place == dead => game.count(kill.of, Event::Suicide, 1),
        Some(by) if game.team(by.place) == team => game.count(by, Event::TeamKill, 1),
        Some(by) => killed_an_enemy(game, kill, by),
    }
    for place in game.places() {
        if place != dead && game.team(place) != team {
            let mut recent = game.recent(place);
            if recent.last_hit == Some(dead) {
                recent.forget(dead);
                game.remember(place, &recent);
            }
        }
    }
    let longest_killstreak = game.recent(dead).longest_killstreak;
    game.remember(dead, &Recent { longest_killstreak, ..Recent::NOTHING });
}

fn killed_an_enemy(game: &mut impl Match, kill: &Kill, by: Cell) {
    game.count(by, Event::Kill, 1);
    let ways = [
        (Event::HeadshotKill, kill.headshot),
        (Event::CarrierKill, kill.carrier),
        (Event::GrenadeKill, kill.grenade),
        (Event::MeleeKill, kill.melee),
    ];
    for (event, _) in ways.into_iter().filter(|&(_, so)| so) {
        game.count(by, event, 1);
    }
    assisted(game, by.place, kill.of.place);

    let dead = game.recent(kill.of.place);
    if let Some(hit) = dead.last_hit
        && hit != by.place
        && lately(dead.hits[hit.index()], kill.now)
        && kill.weak[hit.index()]
    {
        game.count(by, Event::TeammateRescue, 1);
    }
    if dead.last_kill.is_some() && lately(dead.last_kill, kill.now) {
        game.count(by, Event::Revenge, 1);
    }

    let mut killer = game.recent(by.place);
    killer.killstreak = killer.killstreak.wrapping_add(1);
    killer.longest_killstreak = killer.longest_killstreak.max(killer.killstreak);
    killer.last_kill = NonZeroU32::new(kill.now.0);
    game.remember(by.place, &killer);
}

/// Less damage than this is none.
const NO_DAMAGE: f32 = f32::from_bits(0x3586_37BD);
/// The least share of what a killer's team did that is an assist.
const ASSIST: f32 = 0.1;

/// The killer's teammates who did a tenth of their team's damage have an assist for each kit they did it in.
fn assisted(game: &mut impl Match, killer: Place, dead: Place) {
    let team = game.team(killer);
    let received = game.recent(dead).received;
    let sum = |sum: f32, of: Place| received[of.index()].iter().fold(sum, |sum, damage| sum + damage);
    let total = game.places().filter(|&place| game.team(place) == team).fold(0.0, sum);
    if NO_DAMAGE > total.abs() {
        return;
    }
    let share = 1.0 / total;
    for place in game.places() {
        if place == killer || game.team(place) != team {
            continue;
        }
        for kit in Kit::all() {
            if ASSIST > share * received[place.index()][kit.index()] {
                continue;
            }
            game.count(Cell { place, kit }, Event::Assist, 1);
        }
    }
}

/// A hit took health. It is a bullet's when it is `counted` and was not the gun's own stock.
pub fn hit(game: &mut impl Match, by: Option<Cell>, of: Place, counted: bool, melee: bool) {
    if let Some(by) = by
        && game.team(by.place) != game.team(of)
        && counted
        && !melee
    {
        game.count(by, Event::BulletHit, 1);
    }
}

/// An enemy, or nobody, took health.
#[expect(clippy::assign_op_pattern, reason = "of two NaNs the original keeps the one that is added")]
pub fn hurt(game: &mut impl Match, by: Option<Cell>, of: Place, amount: f32) {
    if let Some(by) = by
        && game.team(by.place) != game.team(of)
    {
        let mut recent = game.recent(of);
        let received = &mut recent.received[by.place.index()][by.kit.index()];
        *received = amount + *received;
        game.remember(of, &recent);
    }
}

/// A trap hit somebody.
pub fn trapped(game: &mut impl Match, now: GameTime, by: Cell, of: Place) {
    if game.team(by.place) != game.team(of) {
        let mut recent = game.recent(by.place);
        recent.hits[of.index()] = NonZeroU32::new(now.0);
        recent.last_hit = Some(of);
        game.remember(by.place, &recent);
        game.count(by, Event::TrapHit, 1);
    }
}

/// The match is over: who was there, who won, and who has no protection level yet.
pub fn finished(game: &mut impl Match, winner: Team, there: impl Fn(Place) -> bool, new: impl Fn(Place) -> bool) {
    for place in game.places() {
        let won = game.team(place) == winner;
        let ends = [(Event::Participating, there(place)), (Event::Won, won), (Event::NewPlayerMatch, new(place))];
        for (event, _) in ends.into_iter().filter(|&(_, so)| so) {
            game.count(Cell { place, kit: Kit::FIRST }, event, 1);
        }
    }
}

/// What a player does with a battery that changes the teams' stocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stock {
    /// Into their own team's container,
    Put,
    /// or out of the other's.
    Take,
}

/// The teams' batteries after it.
pub fn stocked(mut batteries: [u8; 2], team: Team, change: Stock) -> [u8; 2] {
    match change {
        Stock::Put => {
            let own = batteries.get_mut(team.0 as usize).expect("statistics: a team with a container");
            *own = own.wrapping_add(1);
        }
        Stock::Take => {
            let other = &mut batteries[usize::from(team == Team(0))];
            *other = other.wrapping_sub(1);
        }
    }
    batteries
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two teams of two: places 0 and 1 against 2 and 3.
    struct Table {
        counts: [[u16; Event::COUNT * Kit::COUNT]; Place::COUNT],
        recent: [Recent; Place::COUNT],
    }

    impl Match for Table {
        fn places(&self) -> impl Iterator<Item = Place> + Clone + 'static {
            Place::all().take(4)
        }
        fn team(&self, place: Place) -> Team {
            Team(u32::from(place.get() / 2))
        }
        fn recent(&self, place: Place) -> Recent {
            self.recent[place.index()]
        }
        fn remember(&mut self, place: Place, recent: &Recent) {
            self.recent[place.index()] = *recent;
        }
        fn count(&mut self, cell: Cell, event: Event, amount: u16) {
            self.counts[cell.place.index()][event.cell(cell.kit)] += amount;
        }
    }

    impl Table {
        fn new() -> Table {
            Table { counts: [[0; Event::COUNT * Kit::COUNT]; Place::COUNT], recent: [Recent::NOTHING; Place::COUNT] }
        }

        /// What a place did, in any kit.
        fn did(&self, place: u8) -> Vec<(Event, u16)> {
            let counts = self.counts[usize::from(place)];
            let of = |event: Event| Kit::all().map(|kit| counts[event.cell(kit)]).sum();
            Event::ALL.into_iter().map(|event| (event, of(event))).filter(|&(_, count)| count > 0).collect()
        }
    }

    fn cell(place: u8) -> Cell {
        Cell::new(place, 1).unwrap()
    }

    fn kill(now: u32, by: Option<u8>, of: u8) -> Kill {
        Kill {
            now: GameTime(now),
            by: by.map(cell),
            of: cell(of),
            headshot: false,
            melee: false,
            grenade: false,
            carrier: false,
            weak: [true; Place::COUNT],
        }
    }

    #[test]
    fn a_kill_is_counted_for_who_did_it() {
        let mut table = Table::new();
        killed(&mut table, &Kill { headshot: true, ..kill(5_000, Some(0), 2) });
        killed(&mut table, &kill(6_000, Some(0), 1));
        killed(&mut table, &kill(7_000, Some(3), 3));
        killed(&mut table, &kill(8_000, None, 3));
        assert_eq!(table.did(0), [(Event::Kill, 1), (Event::TeamKill, 1), (Event::HeadshotKill, 1)]);
        assert_eq!((table.did(1), table.did(2)), (vec![(Event::Death, 1)], vec![(Event::Death, 1)]));
        assert_eq!(table.did(3), [(Event::Death, 2), (Event::Suicide, 1)]);
        assert_eq!((table.recent[0].killstreak, table.recent[0].last_kill), (1, NonZeroU32::new(5_000)));
    }

    #[test]
    fn a_killer_killed_at_once_is_a_revenge_and_loses_the_streak() {
        for (now, revenged) in [(7_000, true), (7_001, false)] {
            let mut table = Table::new();
            killed(&mut table, &kill(5_000, Some(2), 0));
            killed(&mut table, &kill(now, Some(1), 2));
            assert_eq!(table.did(1).contains(&(Event::Revenge, 1)), revenged);
            assert_eq!(table.recent[2], Recent { longest_killstreak: 1, ..Recent::NOTHING });
        }
    }

    #[test]
    fn a_weak_teammate_a_trap_hit_is_rescued() {
        for (weak, rescued) in [(true, true), (false, false)] {
            let mut table = Table::new();
            trapped(&mut table, GameTime(4_000), cell(2), cell(0).place);
            trapped(&mut table, GameTime(4_500), cell(2), cell(1).place);
            killed(&mut table, &Kill { weak: [weak; Place::COUNT], ..kill(6_000, Some(0), 2) });
            assert_eq!(table.did(0).contains(&(Event::TeammateRescue, 1)), rescued);
        }
        // Whom it hit last is dead: it is whom it hit before.
        let mut table = Table::new();
        trapped(&mut table, GameTime(4_000), cell(2), cell(0).place);
        trapped(&mut table, GameTime(4_500), cell(2), cell(1).place);
        killed(&mut table, &kill(4_600, None, 1));
        assert_eq!((table.recent[2].last_hit, table.did(2)), (Place::new(0), vec![(Event::TrapHit, 2)]));
        killed(&mut table, &kill(4_700, None, 0));
        assert_eq!(table.recent[2].last_hit, None);
    }

    #[test]
    fn a_tenth_of_the_teams_damage_is_an_assist() {
        for (damage, assists) in [(0.09, 0), (0.12, 1)] {
            let mut table = Table::new();
            hurt(&mut table, Some(cell(0)), cell(2).place, 1.0 - damage);
            hurt(&mut table, Some(cell(1)), cell(2).place, damage);
            hurt(&mut table, Some(cell(3)), cell(2).place, 9.0);
            hurt(&mut table, None, cell(2).place, 9.0);
            killed(&mut table, &kill(5_000, Some(0), 2));
            assert_eq!(table.did(1).len(), assists);
            assert!(table.did(3).is_empty());
        }
    }

    #[test]
    fn points_are_rounded_and_a_battery_is_shared_in_hundredths() {
        assert_eq!(Event::Kill.points(1, 25.0), 25);
        assert_eq!(Event::Assist.points(3, 2.5), 8);
        assert_eq!(Event::BringVictoryItem.points(50, 300.0), 150);
        assert_eq!(Event::TeamKill.points(1, -20.0), 0u16.wrapping_sub(20));
        let count = |event, kit| u16::from(event == Event::Kill && kit != Kit::FIRST) * 2;
        assert_eq!(total(count, |event| if event == Event::Kill { 1.6 } else { 100.0 }), 6);
    }

    #[test]
    fn a_new_players_bonus_stays_between_its_bounds() {
        assert_eq!((Event::Death.newbee(4.5), Event::Death.newbee(1.0)), (5.0, 2.0));
        assert_eq!((Event::Kill.newbee(-4.5), Event::Kill.newbee(1.0)), (-5.0, 0.0));
        assert_eq!(Event::Assist.newbee(9.0), 9.0);
    }

    #[test]
    fn every_event_has_one_place_in_a_world() {
        let bits = |events: &[Event]| events.iter().fold(0, |bits, event| bits + event.bit());
        assert_eq!(bits(&Event::IN_A_BYTE) + bits(&Event::IN_A_WORD), (1 << Event::COUNT) - 1);
        assert_eq!(Event::at(27), Some(Event::NewPlayerMatch));
        assert_eq!(Event::at(28), None);
        assert!((0..Cell::COUNT).all(|index| Cell::at(index).map(Cell::index) == Some(index)));
        assert_eq!(Cell::at(Cell::COUNT), None);
    }

    #[test]
    fn a_battery_goes_from_the_others_stock() {
        assert_eq!(stocked([1, 2], Team(1), Stock::Put), [1, 3]);
        assert_eq!(stocked([1, 2], Team(1), Stock::Take), [0, 2]);
        assert_eq!(stocked([1, 2], Team(0), Stock::Take), [1, 1]);
    }
}
