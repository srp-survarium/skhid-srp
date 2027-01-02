//! The statistics of a match: what each place did, what became of each battery, the standing,
//! and what the patches count beside them (each place's weapons, who killed whom, what the
//! places that are out left behind).
//!
//! | kind | most | columns (row bytes, alignment) | written by, read by |
//! |---|---|---|---|
//! | place's record | 20 | `events` 168/2, `received` 240/4, `last_hits` 80/4, `streak` 12/4, `deaths` 168/2 | cold: a score event, a hit and a death write one row; the score reads them at the end |
//! | battery's record | 16 | `carried` 240/4, `status` 12/4, `last_taker` 2/1, `held` 60/1 | hot while one is carried (`carried`, `status`, `held`: its carrier's step), else cold |
//! | a place's weapon | 16 a place | `weapon` 2/2, `held_ms` 4/4, `counts` 24/4 | `held_ms` hot (every step of a living place, for the weapon in its hands); `counts` at a shot, a hit, a kill |
//! | note of a place that is out | 20 | `place` 1/1, `left` 52/4, `stored` 280/4 | cold: written when a player leaves, read when he returns |
//! | the section's shape, the standing | 1 | 2/1, 12/4 | the rules' events |
//!
//! The bounds: the places are the match's 20; the batteries' records are those the format's
//! reader takes at most (`statistics::MAX_BATTERIES`, the gather rule's u16 mask; every
//! shipped map has 10); a place counts 16 weapons (`weapons::WEAPONS`: 15 and the one of no
//! weapon known); a profile holds 69 items (`departed::MAX_ITEMS`). At its bounds the part is
//! 34,658 bytes: the places' records 13,360, the batteries' 5,024, the weapons 9,600, the
//! notes 6,660. In the 5,144 recorded worlds the format's check takes it is 16,308 bytes a
//! world on average for 1,557 on the wire (2,765 at most): the places' records are copied
//! whole whatever they hold.
//!
//! The wire writes most of this sparsely (a mask, then a value for each bit; a count, then
//! cells). The rows are the dense tables a game holds, indexed by [`Place`] and by kit; the
//! sparse form is made by the section's writers beside its readers. Each such list has an
//! entry exactly where the table is not 0 (the writers' own tests), so a 0 here is the wire's
//! absence and nothing else: no row has a flag beside a value.
//!
//! WHAT CHANGES WHICH ROWS THERE ARE
//!
//! | what happens | operation | what holds after it |
//! |---|---|---|
//! | something of a weapon is counted for a place the first time (patch 165, `PlaceWeapons::count`) | [`PlaceWeapons::entry`] | a place's weapons by dictionary id, the one of no weapon known first; a sixteenth is counted as no weapon known, so the table is never full; none ever goes |
//! | a place leaves and is out; it comes back (patch 425, `departed::left`, `entered`) | [`State::note`], `notes.take` | one note a place, by place |
//! | the match is made: a record for each battery | `batteries.push` | made once; all else changes in place |

use core::num::NonZeroU32;

use engine_math::GameTime;
use srp_validate::world as wire;
use srp_validate::world::{Context, Frame, death_block, departed_block, weapon_block};
use srp_validate::writer::Writer;
use weapon_pickup::Record;

use crate::bounds::{KITS, PLACES};
use crate::column::{Cell, Each, Full, List, Row};
use crate::error::{DecodeFault, EncodeFault};
use crate::id::{Kit, Place};
use crate::{fixed, group, index, row, sorted, state_row, table};

/// The score events a record counts (`match_stats_events_dict_enum`).
pub const EVENTS: usize = wire::EVENTS;
/// The batteries' records a section has at most (the module's doc).
pub const MAX_BATTERIES: usize = wire::MAX_BATTERY_RECORDS;
/// The weapons a place counts.
pub const WEAPONS: usize = wire::WEAPONS;
/// The items of a profile: what a note stores a value for each of.
pub const MAX_ITEMS: usize = departed_block::MAX_ITEMS;

/// A battery's record is found by the battery's number in the gather rule: the one id of a
/// battery.
pub use crate::rules::BatteryIx;
const _: () = assert!(MAX_BATTERIES == crate::rules::MAX_BATTERIES);

index! {
    /// One of a place's counted weapons: its rank among them, rising by dictionary id, the
    /// one of no weapon known first.
    pub struct WeaponIx(u8) < WEAPONS;
    /// A note: its rank among them, rising by place.
    pub struct NoteIx(u8) < PLACES;
}

/// One of the match's two teams: the rules' own.
pub use crate::rules::Team;

/// The leader the standing names (`m_winner_team`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Winner {
    First,
    Second,
    Draw,
    /// No rule's event yet.
    Undecided,
    /// The statistics' match init has not run.
    Unset,
}

impl Winner {
    pub const fn team(self) -> Option<Team> {
        match self {
            Winner::First => Some(Team::First),
            Winner::Second => Some(Team::Second),
            Winner::Draw | Winner::Undecided | Winner::Unset => None,
        }
    }
}

/// Whether a battery's record has who took it out of a container last (patch 92's extension;
/// the stock record leaves it out, and a world of before the extension has none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastTaker {
    NotRecorded,
    Saved(Option<Place>),
}

/// What the game that wrote the world counts beside the statistics. Each block stands after
/// the one before it, so a game that keeps one keeps those before too; a world of an older
/// game ends earlier, and a game that loaded one writes no more than it had.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Keeps {
    Nothing,
    /// Each place's weapons (exe patch 165).
    Weapons,
    /// And who killed whom (the same patch, from 2026-12-14).
    Deaths,
    /// And the notes of the places that are out (exe patch 425).
    Notes,
}

/// When a place last hit another: after the match's first millisecond (the game's 0 is "never",
/// and it writes no time for it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct HitAt(NonZeroU32);

// Its one number, and never nought.
crate::told::one_number!(HitAt(NonZeroU32), or none);

impl HitAt {
    pub const fn of_ms(ms: u32) -> Option<HitAt> {
        match NonZeroU32::new(ms) {
            Some(ms) => Some(HitAt(ms)),
            None => None,
        }
    }

    pub const fn time(self) -> GameTime {
        GameTime(self.0.get())
    }
}

/// What a place that left was in and had dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Left {
    /// The kit it was in, which its next spawn is a change from.
    pub kit: Kit,
    /// Its weapon-pickup record as a removal leaves it: its drop alone.
    pub record: Record,
}

row! {
    /// The section's shape.
    pub struct Shape[size 2, align 1] {
        /// The places that have a record: the roster's, 20 in a match that takes late joiners.
        pub places: u8 = 0,
        pub keeps: Keeps = Keeps::Nothing,
    }

    /// `events[preset][event]`: what a place did, by the kit it was in.
    pub struct Events[size 168, align 2] {
        pub counts: [[u16; EVENTS]; KITS] = [[0; EVENTS]; KITS],
    }

    /// `received_damage[preset][inflictor]`: the damage a place took from each other, by the
    /// kit it was in.
    pub struct Received[size 240, align 4] {
        pub damage: [[f32; PLACES]; KITS] = [[0.0; PLACES]; KITS],
    }

    pub struct Streak[size 12, align 4] {
        /// `last_killed_enemy_ms`.
        pub last_kill: GameTime = GameTime(0),
        /// `newbee_bonus_player_action_coef`.
        pub newbie_coef: f32 = 0.0,
        pub longest_killstreak: u16 = 0,
        /// `last_hit_enemy_id`.
        pub last_hit_enemy: Option<Place> = None,
        pub killstreak: u8 = 0,
    }

    /// A victim's deaths at one hand, and how they were dealt.
    pub struct Dealt[size 8, align 2] {
        pub deaths: u16 = 0,
        pub headshots: u16 = 0,
        /// By a gun's own stock.
        pub melee: u16 = 0,
        pub grenade: u16 = 0,
    }

    /// A victim's deaths by who is credited with each.
    pub struct Hands[size 168, align 2] {
        /// At another place's hand.
        pub by: [Dealt; PLACES] = [Dealt { deaths: 0, headshots: 0, melee: 0, grenade: 0 }; PLACES],
        /// At nobody's: the world's, or its own.
        pub nobody: Dealt = Dealt { deaths: 0, headshots: 0, melee: 0, grenade: 0 },
    }

    /// `carried_distances[preset][player]`: how far each place carried a battery.
    pub struct Carried[size 240, align 4] {
        pub distance: [[f32; PLACES]; KITS] = [[0.0; PLACES]; KITS],
    }

    pub struct BatteryStatus[size 12, align 4] {
        /// `nearest_positions[team]`: a ratio of distances, which the game can make no number.
        pub nearest: [f32; 2] = [0.0; 2],
        /// The team it was delivered for last; `None`: not delivered in its life.
        pub owner: Option<Team> = None,
        pub first_finder: Option<Place> = None,
        /// Patch 92: how near each team's container it came in its life (0 not carried yet,
        /// else the 10 m steps and one).
        pub progress: [u8; 2] = [0; 2],
    }

    /// Patch 92: the steps each carrier holds of a battery, `[place][kit]`.
    pub struct Held[size 60, align 1] {
        pub steps: [[u8; KITS]; PLACES] = [[0; KITS]; PLACES],
    }

    /// The standing: the statistics' tail.
    pub struct Standing[size 12, align 4] {
        /// `m_active_in_match_players_mask`: written in Team Deathmatch alone, and any u32
        /// elsewhere (nothing sets it).
        pub active_mask: u32 = 0,
        /// Batteries, tickets, research points or artefacts, by the mode.
        pub team_points: [u16; 2] = [0; 2],
        pub team_victory_items: [u8; 2] = [0; 2],
        pub winner: Winner = Winner::Unset,
        pub spare: u8 = 0,
    }

    /// What a place did with one weapon.
    pub struct WeaponCounts[size 24, align 4] {
        /// Pain taken off enemies, in 1/10000 of a pain pool.
        pub damage: u32 = 0,
        /// Killer to victim in decimetres, summed over the kills.
        pub kill_distance: u32 = 0,
        pub kills: u16 = 0,
        pub headshots: u16 = 0,
        pub wall_kills: u16 = 0,
        pub ricochet_kills: u16 = 0,
        pub deaths: u16 = 0,
        pub shots: u16 = 0,
        pub hits: u16 = 0,
        /// Decimetres.
        pub longest_kill: u16 = 0,
    }
}

state_row! {
    Winner[size 1, align 1] = Winner::Unset;
    Keeps[size 1, align 1] = Keeps::Nothing;
    LastTaker[size 2, align 1] = LastTaker::NotRecorded;
    Option<HitAt>[size 4, align 4] = None;
    Option<wire::DictId>[size 2, align 2] = None;
    Left[size 52, align 4] = Left { kit: Kit::FIRST, record: Record::EMPTY };
}

fixed! {
    /// What the statistics hold of each place.
    pub struct Records[Place; PLACES] {
        cold events: Events,
        cold received: Received,
        /// `last_hit_ms[receiver]`: when it last hit each other place.
        cold last_hits: [Option<HitAt>; PLACES],
        cold streak: Streak,
        /// Who killed it (exe patch 165).
        cold deaths: Hands,
    }
}

table! {
    /// The batteries' records, by battery: as many as the match has batteries, from its start.
    pub struct Batteries[BatteryIx; MAX_BATTERIES] of Battery with set {
        hot carried: Carried,
        hot status: BatteryStatus,
        cold last_taker: LastTaker,
        hot held: Held,
    }

}

sorted! {
    /// One place's weapons (exe patch 165), by the items dictionary's id; `None`, no weapon
    /// known, is the first row then. A weapon comes when something of it is first counted
    /// ([`PlaceWeapons::entry`]) and never goes.
    pub struct PlaceWeapons[WeaponIx; WEAPONS] of Weapon by weapon: Option<wire::DictId> {
        /// The time in the place's hands while alive.
        hot held_ms: u32,
        cold counts: WeaponCounts,
    }

    /// The places that left and are out (exe patch 425), by place: written when one leaves
    /// ([`State::note`]), taken when it comes back (`notes.take`).
    pub struct Notes[NoteIx; PLACES] of Note by place: Place {
        cold left: Left,
        /// Each item of the place's profile: a stack's amount in store, or a condition.
        cold stored: List<u32, MAX_ITEMS>,
    }
}

group! {
    /// The statistics section of a world.
    pub struct State {
        pub shape: Cell<Shape> = Cell::EMPTY,
        pub records: Records = Records::EMPTY,
        pub batteries: Batteries = Batteries::EMPTY,
        pub standing: Cell<Standing> = Cell::EMPTY,
        pub weapons: Each<Place, PlaceWeapons, PLACES> = Each::of([PlaceWeapons::EMPTY; PLACES]),
        pub notes: Notes = Notes::EMPTY,
    }
}

impl PlaceWeapons {
    /// Whether one more weapon fits beside the row of no weapon known, there or not yet.
    fn room_for_a_weapon(&self) -> bool {
        self.len() < if self.has(None) { WEAPONS } else { WEAPONS - 1 }
    }

    /// The row something of `weapon` is counted in, made when it has none yet
    /// (`srp_validate::world::weapons::PlaceWeapons::count`, the rule's one definition): a
    /// weapon with no row and no room for one (fifteen others) is counted as no weapon
    /// known. So the table is never full.
    pub fn entry(&mut self, weapon: Option<wire::DictId>) -> Result<WeaponIx, Full> {
        let weapon = weapon.filter(|known| self.has(Some(*known)) || self.room_for_a_weapon());
        match self.find(weapon) {
            Some(id) => Ok(id),
            None => self.put(Weapon {
                weapon,
                held_ms: 0,
                counts: WeaponCounts::EMPTY,
            }),
        }
    }
}

impl State {
    /// A place leaves and is out (`departed::left`): what it was in and had, until it comes
    /// back (`notes.take`).
    pub fn note(
        &mut self,
        place: Place,
        left: Left,
        stored: List<u32, MAX_ITEMS>,
    ) -> Result<NoteIx, Full> {
        self.notes.put(Note {
            place,
            left,
            stored,
        })
    }
}

fn place_of(place: srp_validate::Place) -> Result<Place, DecodeFault> {
    Place::of_wire(place.get()).ok_or(DecodeFault::Unchecked)
}

fn maybe_place_of(place: Option<srp_validate::Place>) -> Result<Option<Place>, DecodeFault> {
    place.map(place_of).transpose()
}

/// A table by place and kit of the values the wire names, 0 where it names none.
fn by_kit<T>(of: impl Fn(usize) -> Option<[Option<T>; PLACES]>, value: impl Fn(T) -> f32) -> [[f32; PLACES]; KITS] {
    core::array::from_fn(|kit| of(kit).map_or([0.0; PLACES], |named| named.map(|one| one.map_or(0.0, &value))))
}

pub(crate) fn decode(frame: &Frame<'_>, context: &Context<'_>, into: &mut State) -> Result<(), DecodeFault> {
    let read = wire::Statistics::read_of(&frame.statistics(), context).map_err(|_| DecodeFault::Unchecked)?;
    for place in Place::all() {
        into.records.clear(place);
        into.weapons[place].clear();
    }
    into.batteries.clear();
    into.notes.clear();

    let places = u8::try_from(context.places).map_err(|_| DecodeFault::Unchecked)?;
    for (place, record) in Place::first(context.places).zip(read.players()) {
        // A count a game does not hold (`held_events`): no world of a game's has it.
        let counts = record.held_events().ok_or(DecodeFault::Unchecked)?;
        into.records.events[place] = Events { counts };
        into.records.received[place] = Received {
            damage: by_kit(|kit| record.received_damage(kit).copied(), srp_validate::Positive::get),
        };
        into.records.last_hits[place] = record.last_hit_ms().map(|time| time.and_then(|time| HitAt::of_ms(time.get())));
        into.records.streak[place] = Streak {
            last_kill: GameTime(record.last_killed_enemy_ms()),
            newbie_coef: record.newbee_bonus_player_action_coef().get(),
            longest_killstreak: record.longest_killstreak(),
            last_hit_enemy: maybe_place_of(record.last_hit_enemy())?,
            killstreak: record.killstreak(),
        };
    }
    for battery in read.batteries() {
        let mut held = Held { steps: [[0; KITS]; PLACES] };
        for (steps, said) in held.steps.iter_mut().flatten().zip(battery.held_steps()) {
            *steps = said.map_or(0, core::num::NonZeroU8::get);
        }
        into.batteries.push(Battery {
            carried: Carried {
                distance: by_kit(|kit| battery.carried_distances(kit).copied(), srp_validate::Positive::get),
            },
            status: BatteryStatus {
                nearest: battery.nearest_positions().map(f32::from_bits),
                owner: match battery.owner_team() {
                    wire::OwnerTeam::Never => None,
                    wire::OwnerTeam::Team(srp_validate::Team::First) => Some(Team::First),
                    wire::OwnerTeam::Team(srp_validate::Team::Second) => Some(Team::Second),
                },
                first_finder: maybe_place_of(battery.first_finder())?,
                progress: battery.progress(),
            },
            last_taker: match battery.last_taker() {
                wire::LastTaker::NotRecorded => LastTaker::NotRecorded,
                wire::LastTaker::Saved(taker) => LastTaker::Saved(maybe_place_of(taker)?),
            },
            held,
        })?;
    }
    let tail = read.tail();
    into.standing.set(Standing {
        active_mask: tail.active_in_match_players_mask(),
        team_points: tail.team_points(),
        team_victory_items: tail.team_victory_items(),
        winner: match tail.winner_team() {
            wire::Winner::Team(srp_validate::Team::First) => Winner::First,
            wire::Winner::Team(srp_validate::Team::Second) => Winner::Second,
            wire::Winner::Draw => Winner::Draw,
            wire::Winner::Undecided => Winner::Undecided,
            wire::Winner::Unset => Winner::Unset,
        },
        spare: 0,
    });

    let mut keeps = Keeps::Nothing;
    if let Some(weapons) = read.weapons() {
        keeps = Keeps::Weapons;
        for (place, counted) in Place::first(context.places).zip(weapons.places()) {
            for counts in counted.counts() {
                into.weapons[place].put(Weapon {
                    weapon: counts.weapon(),
                    held_ms: counts.held_ms(),
                    counts: WeaponCounts {
                        damage: counts.damage(),
                        kill_distance: counts.kill_distance(),
                        kills: counts.kills(),
                        headshots: counts.headshots(),
                        wall_kills: counts.wall_kills(),
                        ricochet_kills: counts.ricochet_kills(),
                        deaths: counts.deaths(),
                        shots: counts.shots(),
                        hits: counts.hits(),
                        longest_kill: counts.longest_kill(),
                    },
                })?;
            }
        }
    }
    if let Some(deaths) = read.deaths() {
        keeps = Keeps::Deaths;
        let dealt = |counts: wire::DeathCounts| Dealt {
            deaths: counts.deaths(),
            headshots: counts.headshots(),
            melee: counts.melee(),
            grenade: counts.grenade(),
        };
        for (victim, died) in Place::first(context.places).zip(deaths.places()) {
            let mut hands = Hands {
                nobody: dealt(died.by(None)),
                ..<Hands as Row>::EMPTY
            };
            for (by, killer) in hands.by.iter_mut().zip(srp_validate::Place::all()) {
                *by = dealt(died.by(Some(killer)));
            }
            into.records.deaths[victim] = hands;
        }
    }
    match read.departed() {
        wire::Notes::None => {}
        // A game drops notes that do not read and goes on noting (`departed.rs`): so does this.
        wire::Notes::Unread(_) => keeps = Keeps::Notes,
        wire::Notes::Read(departed) => {
            keeps = Keeps::Notes;
            for (place, kept) in departed.places() {
                let mut stored = <List<u32, MAX_ITEMS> as Row>::EMPTY;
                for value in kept.stored().items() {
                    stored.push(*value, "a note's stored items")?;
                }
                into.notes.put(Note {
                    place: place_of(place)?,
                    left: Left {
                        kit: Kit::of_wire(kept.kit().get()).ok_or(DecodeFault::Unchecked)?,
                        record: kept.record(),
                    },
                    stored,
                })?;
            }
        }
    }
    into.shape.set(Shape { places, keeps });
    Ok(())
}

fn wire_place(place: Place) -> Result<srp_validate::Place, EncodeFault> {
    srp_validate::Place::new(place.wire()).ok_or(EncodeFault::Unsayable("a place past the wire's"))
}

fn maybe_wire_place(place: Option<Place>) -> Result<Option<srp_validate::Place>, EncodeFault> {
    place.map(wire_place).transpose()
}

/// A place's weapons as the block's writer takes them.
fn wire_weapons(weapons: &PlaceWeapons) -> Result<wire::PlaceWeapons, EncodeFault> {
    wire::PlaceWeapons::of(weapons.ids().map(|id| {
        let WeaponCounts {
            damage,
            kill_distance,
            kills,
            headshots,
            wall_kills,
            ricochet_kills,
            deaths,
            shots,
            hits,
            longest_kill,
        } = weapons.counts[id];
        wire::WeaponCounts::of(wire::WeaponCountFields {
            weapon: weapons.weapon[id],
            kills,
            headshots,
            wall_kills,
            ricochet_kills,
            deaths,
            shots,
            hits,
            damage,
            kill_distance,
            longest_kill,
            held_ms: weapons.held_ms[id],
        })
    }))
    .ok_or(EncodeFault::Unsayable("a place's weapons past the block's"))
}

/// A victim's deaths as the block's writer takes them.
fn wire_deaths(hands: &Hands) -> wire::PlaceDeaths {
    let counts = |dealt: &Dealt| wire::DeathCounts::of(dealt.deaths, dealt.headshots, dealt.melee, dealt.grenade);
    srp_validate::Place::all()
        .zip(&hands.by)
        .fold(wire::PlaceDeaths::NONE.with(None, counts(&hands.nobody)), |died, (killer, dealt)| {
            died.with(Some(killer), counts(dealt))
        })
}

/// A note as the block's writer takes it.
fn wire_note(left: &Left, stored: &List<u32, MAX_ITEMS>) -> Result<wire::Kept, EncodeFault> {
    let kit = weapon_pickup::Kit::new(left.kit.wire()).ok_or(EncodeFault::Unsayable("a kit past the wire's"))?;
    let stored = wire::Stored::of(stored.iter().copied()).ok_or(EncodeFault::Unsayable("a note of over 69 items"))?;
    Ok(wire::Kept::new(kit, left.record, stored))
}

pub(crate) fn encode(from: &State, out: &mut Writer<'_>) -> Result<(), EncodeFault> {
    let Shape { places, keeps } = *from.shape.get();
    let places = || Place::first(usize::from(places));
    for place in places() {
        let streak = from.records.streak[place];
        wire::PlayerFields {
            events: &from.records.events[place].counts,
            received_damage: &from.records.received[place].damage,
            last_hit_ms: &from.records.last_hits[place].map(|hit| hit.map(|hit| hit.0)),
            last_killed_enemy_ms: streak.last_kill.0,
            last_hit_enemy: maybe_wire_place(streak.last_hit_enemy)?,
            killstreak: streak.killstreak,
            newbee_bonus_player_action_coef: streak.newbie_coef,
            longest_killstreak: streak.longest_killstreak,
        }
        .write(out)?;
    }
    for id in from.batteries.ids() {
        let status = from.batteries.status[id];
        wire::BatteryFields {
            carried_distances: &from.batteries.carried[id].distance,
            nearest_positions: status.nearest,
            owner_team: match status.owner {
                None => wire::OwnerTeam::Never,
                Some(Team::First) => wire::OwnerTeam::Team(srp_validate::Team::First),
                Some(Team::Second) => wire::OwnerTeam::Team(srp_validate::Team::Second),
            },
            first_finder: maybe_wire_place(status.first_finder)?,
            progress: status.progress,
            last_taker: match from.batteries.last_taker[id] {
                LastTaker::NotRecorded => wire::LastTaker::NotRecorded,
                LastTaker::Saved(taker) => wire::LastTaker::Saved(maybe_wire_place(taker)?),
            },
            held_steps: &from.batteries.held[id].steps,
        }
        .write(out)?;
    }
    let standing = from.standing.get();
    wire::TailFields {
        team_points: standing.team_points,
        team_victory_items: standing.team_victory_items,
        winner_team: match standing.winner {
            Winner::First => wire::Winner::Team(srp_validate::Team::First),
            Winner::Second => wire::Winner::Team(srp_validate::Team::Second),
            Winner::Draw => wire::Winner::Draw,
            Winner::Undecided => wire::Winner::Undecided,
            Winner::Unset => wire::Winner::Unset,
        },
        active_in_match_players_mask: standing.active_mask,
    }
    .write(out)?;

    // Each block says its length before its entries: the entries are made twice, once to
    // count them and once to write them, a place at a time (a whole block made first would be
    // some 10 KB of the caller's stack).
    if keeps >= Keeps::Weapons {
        let mut length = 0;
        for place in places() {
            length += wire_weapons(&from.weapons[place])?.block_len();
        }
        weapon_block::write_head(out, length)?;
        for place in places() {
            wire_weapons(&from.weapons[place])?.write(out)?;
        }
    }
    if keeps >= Keeps::Deaths {
        let length = places().map(|victim| wire_deaths(&from.records.deaths[victim]).block_len()).sum();
        death_block::write_head(out, length)?;
        for victim in places() {
            wire_deaths(&from.records.deaths[victim]).write_into(out)?;
        }
    }
    if keeps >= Keeps::Notes {
        let mut length = 0;
        for id in from.notes.ids() {
            length += wire_note(&from.notes.left[id], &from.notes.stored[id])?.block_len();
        }
        departed_block::write_head(out, length)?;
        for id in from.notes.ids() {
            wire_note(&from.notes.left[id], &from.notes.stored[id])?
                .write_into(wire_place(from.notes.place[id])?, out)?;
        }
    }
    Ok(())
}

// What each of these says of a world, for its number (`crate::told`).

crate::told::a_set!(Winner, Keeps);

impl crate::told::Tells for LastTaker {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        match self {
            LastTaker::NotRecorded => to.byte(0),
            LastTaker::Saved(v0) => {
                to.byte(1);
                crate::told::Tells::tell(v0, to);
            }
        }
    }
}

impl crate::told::Tells for Left {
    fn tell<S: crate::told::Sink>(&self, to: &mut S) {
        crate::told::Tells::tell(&self.kit, to);
        crate::told::Tells::tell(&self.record, to);
    }
}
