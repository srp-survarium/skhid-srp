//! Patch 425: a player who comes back into the match is the same in every
//! game (docs/notes/client_patch.md).
//!
//! A world holds the places that are in the match alone. What a place had
//! left when its player went (the kit it was in, its items' amounts and their
//! wear, its open drop) stayed in the games that were there, and a game that loaded the
//! match while he was away had that place as new: at his return the two were
//! out of step, and stayed so.
//!
//! - Where a place is taken out, each game notes that of it. Every game that
//!   is there has the same, for it was in the world until that tick.
//! - The notes are saved in the statistics' section of a world, after patch
//!   165's tables, and loaded with it: a rollback, a resync and a late
//!   joiner have them as every game does, and the match server checks them.
//! - Where the place is put in again, its note is given back, in every game,
//!   before the tick's spawn. What a game had of the place meanwhile does
//!   not matter: not the newcomer's nothing, nor what a rollback past the
//!   leave left behind. Its kits start anew: their guns as at a change of kit,
//!   no grenade chosen.
//!
//! A bad note refuses no world. One that does not read, or is of a place that
//! is in, is dropped where the world is loaded, with a line in the log, and
//! this game goes on noting: it writes a block as the others do. One that is
//! not of the place's kits or its profile's count of items stays in the
//! worlds, as in every game's, and is ignored whole at the entry.
//!
//! The place is the player: a place keeps its profile and its kits' players
//! for the match, whoever comes (the match server gives a newcomer a place of
//! its own, never one that was used; its stand-ins play a place's own kits).
//! Not so a body's place in a mission, which the server gives to one man after
//! another: the command of his life says who comes. For the one who left it is
//! as for a player. A new man has what the place's profile had at the match's
//! start, and nothing of the last one but his open drop, which lies where he
//! left it.
//!
//! A game that loaded a world without the notes (one recorded before this
//! patch) notes nothing from there on and gives nothing back: such a match
//! plays as it was recorded.

#![forbid(unsafe_code)]

use srp_validate::world::departed_block::{encode, Table, MAX_BLOCK};
use srp_validate::world::{BadNote, Counted, Departed, Kept, Notes, Stored};
use srp_validate::{Place, Places};
use ::mission_rule::Comes;
use ::weapon_pickup::{Kit, Record};

use crate::mission_rule::Man;
use crate::vostok::departed::{self as game, Turn};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::weapon_stats::{self, Loading, Saving, Statistics, PLACES};
use crate::vostok::{Context, Flow, Lock, NoExit, Thread};
use crate::{mission_rule, weapon_pickup};

/// Whether the live match's leaves are noted. The statistics are the
/// match's own object, made with it and saved and loaded in its worlds:
/// their life is the notes'.
enum Noting {
    /// Not since they were last zero: they came from a world without the
    /// notes (or no statistics were made yet).
    Off,
    /// Since `of`'s records were zero, or from a world that had the notes.
    On { of: Statistics, left: Table },
}

impl Noting {
    fn zeroed(&mut self, of: Statistics) {
        *self = Noting::On { of, left: Table::NONE };
    }

    /// Patch 165 counts wherever this notes: the same events begin both, and
    /// a world with the notes has its tables. So a block is never written
    /// with none before it.
    ///
    /// Of the world's notes those are kept that are no place's `in_world`. What
    /// was dropped, for the log. Only a world without a block turns this off:
    /// with a bad one, the others write a block on, and so does this game.
    fn loaded(&mut self, of: Statistics, notes: Notes<'_>, in_world: Places) -> Option<BadNote> {
        match notes {
            Notes::Read(departed) => {
                let mut left = Table::of(&departed);
                let dropped = left.forget(in_world);
                *self = Noting::On { of, left };
                dropped.map(BadNote::InTheWorld)
            }
            Notes::Unread(fault) => {
                self.zeroed(of);
                Some(BadNote::Unread(fault))
            }
            Notes::None => {
                // Another statistics' load says nothing of the ones noted.
                if self.table(of).is_some() {
                    *self = Noting::Off;
                }
                None
            }
        }
    }

    /// The notes of `of`'s match, while they are kept.
    fn table(&mut self, of: Statistics) -> Option<&mut Table> {
        match self {
            Noting::On { of: noted, left } if *noted == of => Some(left),
            _ => None,
        }
    }

    fn left(&mut self, of: Statistics, place: Place, kept: Kept) {
        if let Some(table) = self.table(of) {
            table.note(place, kept);
        }
    }

    fn entered(&mut self, of: Statistics, place: Place) -> Option<Kept> {
        self.table(of)?.take(place)
    }

    /// What a save writes after patch 165's tables: the notes, read back with
    /// the reader of every game and the server. Notes that did not read there
    /// would be in this game's worlds and in no other's; the block of none is
    /// written then. (No table is known that does not read: the types hold
    /// every domain of the block.)
    fn block(&mut self, of: Statistics, out: &mut [u8; MAX_BLOCK]) -> Option<usize> {
        let table = self.table(of)?;
        let block = encode(table, out);
        if matches!(Departed::read(block, PLACES), Ok(Some(_))) {
            return Some(block.len());
        }
        Some(encode(&Table::NONE, out).len())
    }
}

static NOTING: Lock<Noting> = Lock::new(Noting::Off);

/// The guns that the places that are out left lying are gone, for a run of a mission that begins anew.
pub fn forget_drops(thread: &Thread) {
    NOTING.with(thread, |noting| {
        if let Noting::On { left, .. } = noting {
            left.forget_drops();
        }
    });
}

/// A place was taken out of the match, its player's removal done.
pub fn on_left(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some((turn, of)) = game::left(ctx).and_then(|turn| { let of = turn.statistics()?; Some((turn, of)) })
        && let Some((kit, stored)) = turn.kit().zip(turn.stored())
        && let Some(record) = weapon_pickup::kept_record(thread, turn.world(), turn.place())
    {
        NOTING.with(thread, |noting| noting.left(of, turn.place(), Kept::new(kit, record, stored)));
    }
    Flow::Continue
}

/// Who comes into a place.
enum Comer {
    /// The one who left it, or somebody for the first time: the note alone says it.
    ItsOwn,
    /// This man, who has nothing of the last one's but the drop.
    New(New),
}

struct New {
    kit: Kit,
    stored: Stored,
}

/// A place is put into the match, before the tick's spawn.
pub fn on_entered(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(turn) = game::entered(ctx)
        && let Some(of) = turn.statistics()
    {
        let note = NOTING.with(thread, |noting| noting.entered(of, turn.place()));
        if let Some(kept) = brings(who_comes(thread, turn.place(), note.is_some()), note) {
            give_back(ctx, &turn, &kept);
        }
    }
    Flow::Continue
}

/// `noted`: whether somebody has left the place.
fn who_comes(thread: &Thread, place: Place, noted: bool) -> Comer {
    let Some(Man { comes, kit, stored }) = mission_rule::comes(thread, place) else { return Comer::ItsOwn };
    let Some(kit) = Kit::new(kit.get()) else { return Comer::ItsOwn };
    match comes {
        Comes::Again if noted => return Comer::ItsOwn,
        Comes::Again => log::line(&[Text("departed: place "), Dec(u32::from(place.get())),
                                    Text(" is told to come back, and nobody has left it: he comes as a new man")]),
        Comes::New => {}
    }
    Comer::New(New { kit, stored })
}

/// What `comer` brings into a place with this note. None: what the place has as it is.
fn brings(comer: Comer, note: Option<Kept>) -> Option<Kept> {
    match comer {
        Comer::ItsOwn => note,
        Comer::New(New { kit, stored }) => {
            Some(Kept::new(kit, note.map_or(Record::EMPTY, |note| note.record()), stored))
        }
    }
}

/// The note given back whole, or not at all: a kit of one player with the
/// store of another would be worse than the place as this game has it.
fn give_back(ctx: &Context<'_>, turn: &Turn<'_>, kept: &Kept) {
    let thread = ctx.thread();
    let Some(player) = turn.give_back(kept.kit(), kept.stored()) else {
        log::line(&[Text("departed: place "), Dec(u32::from(turn.place().get())), Text(" came back with a note of kit "),
                    Dec(u32::from(kept.kit().get())), Text(" and "), Dec(kept.stored().items().len() as u32),
                    Text(" items, not its own: ignored")]);
        return;
    };
    weapon_pickup::set_kept_record(thread, turn.world(), turn.place(), kept.record());
    turn.renew_kits();
    weapon_pickup::prepare_drop(&player, thread);
}

/// The statistics' constructor: a match begins.
pub fn on_made(ctx: &mut Context<'_>) -> Flow<NoExit> {
    zeroed(ctx, weapon_stats::made(ctx))
}

/// The statistics' reset at a match's end.
pub fn on_reset(ctx: &mut Context<'_>) -> Flow<NoExit> {
    zeroed(ctx, weapon_stats::reset(ctx))
}

fn zeroed(ctx: &Context<'_>, of: Option<Statistics>) -> Flow<NoExit> {
    if let Some(of) = of {
        NOTING.with(ctx.thread(), |noting| noting.zeroed(of));
    }
    Flow::Continue
}

/// The statistics serialized, patch 165's tables after their tail: the
/// notes after those.
pub fn on_save(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(saving) = Saving::at(ctx) {
        let mut out = [0; MAX_BLOCK];
        let of = saving.of();
        // The engine's append runs outside the lock.
        let len = NOTING.with(ctx.thread(), |noting| noting.block(of, &mut out));
        if let Some(block) = len.and_then(|len| out.get(..len)) {
            saving.write(block);
        }
    }
    Flow::Continue
}

/// The notes in what followed a world's tail; none without patch 165's two
/// tables before them, or where those do not read.
fn notes(rest: &[u8]) -> Notes<'_> {
    Counted::read(rest, PLACES).ok().flatten().map_or(Notes::None, |counted| counted.departed())
}

/// The statistics deserialized, before patch 165 takes what followed their
/// tail: the notes in it.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(loading) = Loading::before_taken(ctx) {
        let (of, in_world) = (loading.of(), loading.places_in_world());
        let bad = NOTING.with(ctx.thread(), |noting| noting.loaded(of, notes(loading.rest()), in_world));
        match bad {
            None => {}
            Some(BadNote::InTheWorld(place)) => log::line(&[Text("departed: a world loaded with a note of place "),
                Dec(u32::from(place.get())), Text(", which is in it: dropped")]),
            Some(_) => log::line(&[Text("departed: a world loaded with notes that do not read: none is kept of it")]),
        }
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATCH: Statistics = Statistics::numbered(1);
    const OTHER: Statistics = Statistics::numbered(2);
    /// Patch 165's two tables of no entries, each the version, the length,
    /// twenty counts of 0.
    const TABLES: [u8; 46] = {
        let mut blocks = [0; 46];
        (blocks[0], blocks[1], blocks[23], blocks[24]) = (1, 20, 1, 20);
        blocks
    };

    fn place(place: u8) -> Place {
        Place::new(place).unwrap()
    }

    fn kept(amount: u32) -> Kept {
        let kit = Kit::new(1).unwrap();
        Kept::new(kit, Record::EMPTY, Stored::of([amount, 1.0f32.to_bits()]).unwrap())
    }

    /// What follows the tail in a world the game saves now.
    fn world(noting: &mut Noting) -> Vec<u8> {
        let mut bytes = TABLES.to_vec();
        let mut out = [0; MAX_BLOCK];
        let len = noting.block(MATCH, &mut out).unwrap_or(0);
        bytes.extend(&out[..len]);
        bytes
    }

    #[test]
    fn a_newcomer_gives_back_what_the_others_do() {
        let mut there = Noting::Off;
        there.zeroed(MATCH);
        assert_eq!(world(&mut there), [&TABLES[..], &[1, 0, 0]].concat());
        there.left(MATCH, place(3), kept(7));
        let mut newcomer = Noting::Off;
        newcomer.zeroed(OTHER);
        assert_eq!(newcomer.loaded(OTHER, notes(&world(&mut there)), Places::EMPTY.with(place(1))), None);
        // Told of the leave again, it has nothing of its own to say of it.
        newcomer.left(OTHER, place(3), kept(100));
        assert_eq!(there.entered(MATCH, place(3)), Some(kept(7)));
        assert_eq!(newcomer.entered(OTHER, place(3)), Some(kept(7)));
        // In again: no note, in either, nor in a world.
        assert_eq!((there.entered(MATCH, place(3)), newcomer.entered(OTHER, place(3))), (None, None));
        assert_eq!(world(&mut there).len(), TABLES.len() + 3);
    }

    #[test]
    fn a_new_man_has_of_the_last_one_the_drop_alone() {
        // open, of place 4's kit 1
        let mut drop = [0; Record::BYTES];
        (drop[0], drop[1], drop[Record::BYTES - 1]) = (8, 1 | 1 << 3, 5 | 1 << 5);
        let drop = Record::decode(drop).unwrap();
        let (his, start) = (Kit::new(2).unwrap(), Stored::of([30, 7]).unwrap());
        let left = Kept::new(Kit::new(1).unwrap(), drop, Stored::of([3, 1]).unwrap());
        let new = || Comer::New(New { kit: his, stored: start });
        assert_eq!(brings(new(), Some(left)), Some(Kept::new(his, drop, start)));
        assert_eq!(brings(new(), None), Some(Kept::new(his, Record::EMPTY, start)));
        assert_eq!(brings(Comer::ItsOwn, Some(left)), Some(left));
        assert_eq!(brings(Comer::ItsOwn, None), None);
    }

    #[test]
    fn a_rollback_has_the_worlds_notes() {
        let mut noting = Noting::Off;
        noting.zeroed(MATCH);
        let in_the_match = world(&mut noting);
        noting.left(MATCH, place(5), kept(7));
        let out = world(&mut noting);
        assert_eq!(noting.entered(MATCH, place(5)), Some(kept(7)));
        // Back to before the entry: it is played again with the same note.
        noting.loaded(MATCH, notes(&out), Places::EMPTY);
        assert_eq!(noting.entered(MATCH, place(5)), Some(kept(7)));
        // Back to before the leave: another leave is noted then.
        noting.loaded(MATCH, notes(&in_the_match), Places::EMPTY.with(place(5)));
        noting.left(MATCH, place(5), kept(6));
        assert_eq!(noting.entered(MATCH, place(5)), Some(kept(6)));
    }

    #[test]
    fn a_match_recorded_without_the_notes_has_none() {
        let mut noting = Noting::Off;
        noting.left(MATCH, place(1), kept(7));
        assert_eq!((noting.entered(MATCH, place(1)), world(&mut noting).len()), (None, TABLES.len()));
        noting.zeroed(MATCH);
        noting.left(MATCH, place(1), kept(7));
        // Another statistics' load changes nothing of this one's.
        noting.loaded(OTHER, notes(&TABLES), Places::EMPTY);
        assert_eq!(world(&mut noting).len(), TABLES.len() + 3 + 2 + Record::BYTES + 1 + 8);
        assert_eq!(noting.loaded(MATCH, notes(&TABLES), Places::EMPTY), None);
        noting.left(MATCH, place(2), kept(7));
        assert_eq!((noting.entered(MATCH, place(2)), world(&mut noting).len()), (None, TABLES.len()));
        // Until the next match.
        noting.zeroed(MATCH);
        assert_eq!(world(&mut noting).len(), TABLES.len() + 3);
        // Patch 165's first table alone, and tables that do not read: a world without notes.
        assert_eq!((notes(&TABLES[..23]), notes(&TABLES[..30])), (Notes::None, Notes::None));
    }

    #[test]
    fn a_bad_note_is_dropped_and_the_noting_goes_on() {
        let mut there = Noting::Off;
        there.zeroed(MATCH);
        there.left(MATCH, place(3), kept(7));
        there.left(MATCH, place(8), kept(9));
        let good = world(&mut there);
        let nobody_out = [&TABLES[..], &[1, 0, 0]].concat();
        // Cut anywhere, of another version, or with a length past the end: none of it is kept, and the
        // next world has a block all the same.
        let mut bad: Vec<Vec<u8>> = (TABLES.len() + 1..good.len()).map(|len| good[..len].to_vec()).collect();
        for (at, value) in [(0, 2), (1, 0xFF), (3, 20)] {
            let mut bytes = good.clone();
            bytes[TABLES.len() + at] = value;
            bad.push(bytes);
        }
        for bytes in bad {
            let mut newcomer = Noting::Off;
            newcomer.zeroed(MATCH);
            newcomer.left(MATCH, place(1), kept(5));
            assert!(matches!(newcomer.loaded(MATCH, notes(&bytes), Places::EMPTY), Some(BadNote::Unread(_))));
            assert_eq!(world(&mut newcomer), nobody_out);
            newcomer.left(MATCH, place(3), kept(7));
            assert_eq!(newcomer.entered(MATCH, place(3)), Some(kept(7)));
        }
        // A place that is in the world: its note alone is dropped.
        let mut newcomer = Noting::Off;
        let in_world = Places::EMPTY.with(place(8)).with(place(0));
        assert_eq!(newcomer.loaded(MATCH, notes(&good), in_world), Some(BadNote::InTheWorld(place(8))));
        assert_eq!((newcomer.entered(MATCH, place(8)), newcomer.entered(MATCH, place(3))), (None, Some(kept(7))));
    }

    #[test]
    fn a_place_that_leaves_twice_has_the_later_note() {
        let mut noting = Noting::Off;
        noting.zeroed(MATCH);
        for amount in [7, 6] {
            noting.left(MATCH, place(5), kept(amount));
            // Told again while it is out, whatever this game has of it by then.
            noting.left(MATCH, place(5), kept(1));
            assert_eq!(noting.entered(MATCH, place(5)), Some(kept(amount)));
        }
    }
}
