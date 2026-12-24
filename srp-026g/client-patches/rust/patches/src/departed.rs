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
//! A game that loaded a world without the notes (one recorded before this
//! patch) notes nothing from there on and gives nothing back: such a match
//! plays as it was recorded.

#![forbid(unsafe_code)]

use srp_validate::world::departed_block::{encode, Table, MAX_BLOCK};
use srp_validate::world::{Counted, Kept};
use srp_validate::Place;

use crate::vostok::departed::{self as game, Turn};
use crate::vostok::log::{self, Piece::{Dec, Text}};
use crate::vostok::weapon_stats::{self, Loading, Saving, Statistics, PLACES};
use crate::vostok::{Context, Flow, Lock, NoExit};
use crate::weapon_pickup;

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
    fn loaded(&mut self, of: Statistics, left: Option<Table>) {
        match left {
            Some(left) => *self = Noting::On { of, left },
            // Another statistics' load says nothing of the ones noted.
            None if self.table(of).is_some() => *self = Noting::Off,
            None => {}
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

    /// What a save writes after patch 165's tables.
    fn block<'b>(&mut self, of: Statistics, out: &'b mut [u8; MAX_BLOCK]) -> Option<&'b [u8]> {
        Some(encode(self.table(of)?, out))
    }
}

static NOTING: Lock<Noting> = Lock::new(Noting::Off);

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

/// A place is put into the match, before the tick's spawn.
pub fn on_entered(ctx: &mut Context<'_>) -> Flow<NoExit> {
    let thread = ctx.thread();
    if let Some(turn) = game::entered(ctx)
        && let Some(of) = turn.statistics()
        && let Some(kept) = NOTING.with(thread, |noting| noting.entered(of, turn.place()))
    {
        give_back(ctx, &turn, &kept);
    }
    Flow::Continue
}

fn give_back(ctx: &Context<'_>, turn: &Turn<'_>, kept: &Kept) {
    let (kit, items) = (turn.put_in(kept.kit()), turn.store(kept.stored()));
    if !kit || !items {
        log::line(&[Text("departed: place "), Dec(u32::from(turn.place().get())), Text(" came back with a note of kit "),
                    Dec(u32::from(kept.kit().get())), Text(" and "), Dec(kept.stored().items().len() as u32), Text(" items: "),
                    Text(if kit { "its profile has other items" } else { "it has no such kit" })]);
    }
    weapon_pickup::set_kept_record(ctx.thread(), turn.world(), turn.place(), kept.record());
    turn.renew_kits();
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
        let len = NOTING.with(ctx.thread(), |noting| Some(noting.block(of, &mut out)?.len()));
        if let Some(block) = len.and_then(|len| out.get(..len)) {
            saving.write(block);
        }
    }
    Flow::Continue
}

/// The notes in what followed a world's tail; none for a world without
/// them, and for blocks that do not read.
fn loaded(rest: &[u8]) -> Option<Table> {
    Some(Table::of(&Counted::read(rest, PLACES).ok()??.departed()?))
}

/// The statistics deserialized, before patch 165 takes what followed their
/// tail: the notes in it.
pub fn on_load(ctx: &mut Context<'_>) -> Flow<NoExit> {
    if let Some(loading) = Loading::before_taken(ctx) {
        let (of, left) = (loading.of(), loaded(loading.rest()));
        NOTING.with(ctx.thread(), |noting| noting.loaded(of, left));
    }
    Flow::Continue
}

#[cfg(test)]
mod tests {
    use super::*;
    use srp_validate::world::Stored;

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
        let kit = ::weapon_pickup::Kit::new(1).unwrap();
        Kept::new(kit, ::weapon_pickup::Record::EMPTY, Stored::of([amount, 1.0f32.to_bits()]).unwrap())
    }

    /// What follows the tail in a world the game saves now.
    fn world(noting: &mut Noting) -> Vec<u8> {
        let mut bytes = TABLES.to_vec();
        bytes.extend(noting.block(MATCH, &mut [0; MAX_BLOCK]).unwrap_or_default());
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
        newcomer.loaded(OTHER, loaded(&world(&mut there)));
        // Told of the leave again, it has nothing of its own to say of it.
        newcomer.left(OTHER, place(3), kept(100));
        assert_eq!(there.entered(MATCH, place(3)), Some(kept(7)));
        assert_eq!(newcomer.entered(OTHER, place(3)), Some(kept(7)));
        // In again: no note, in either, nor in a world.
        assert_eq!((there.entered(MATCH, place(3)), newcomer.entered(OTHER, place(3))), (None, None));
        assert_eq!(world(&mut there).len(), TABLES.len() + 3);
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
        noting.loaded(MATCH, loaded(&out));
        assert_eq!(noting.entered(MATCH, place(5)), Some(kept(7)));
        // Back to before the leave: another leave is noted then.
        noting.loaded(MATCH, loaded(&in_the_match));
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
        noting.loaded(OTHER, loaded(&TABLES));
        assert_eq!(world(&mut noting).len(), TABLES.len() + 3 + 2 + ::weapon_pickup::Record::BYTES + 1 + 8);
        noting.loaded(MATCH, loaded(&TABLES));
        noting.left(MATCH, place(2), kept(7));
        assert_eq!((noting.entered(MATCH, place(2)), world(&mut noting).len()), (None, TABLES.len()));
        // Until the next match.
        noting.zeroed(MATCH);
        assert_eq!(world(&mut noting).len(), TABLES.len() + 3);
        // Notes that do not read are none.
        assert!(loaded(&[&TABLES[..], &[1, 1, 0, 3]].concat()).is_none() && loaded(&TABLES[..23]).is_none());
    }
}
